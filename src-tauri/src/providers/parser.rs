//! Resilient structured JSON parser for LLM reverse-prompting outputs.
//!
//! Capabilities:
//! - Strips Markdown code fences (` ```json ` / ` ``` `) even when surrounded by commentary.
//! - Extracts the first balanced top-level JSON object `{ ... }` without being fooled by braces inside strings.
//! - Repairs trailing commas before `}` or `]` outside quoted strings (never mutating commas inside strings).
//! - Tolerates camelCase / snake_case / common alias differences and missing optional fields.
//! - On failure, returns a clear Chinese `AppError` (`ProviderResponseInvalid`) with `raw_output` preserved.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::models::{
    BoardFieldDef, BoardFieldType, BoardItem, BoardMapDirection, BoardMapEdgeType,
    BoardSelectOption, BoardViewMode, GeneratedBoardMapDraft, GeneratedBoardMapEdge,
    GeneratedBoardMapGroup, GeneratedBoardMapItemNode, GeneratedBoardMapNoteNode,
    GeneratedBoardSampleItem, GeneratedBoardSchema, KnowledgeItemKind, OrganizeResult,
    ReverseStructuredTags, ReverseTargetPresets,
};
use crate::prompts::ParsedReverseOutput;

/// Detailed parse failure preserving both the Chinese diagnostic reason and the original raw output.
#[derive(Debug, Clone)]
pub struct ParseReverseError {
    pub reason: String,
    pub raw_text: String,
}

impl ParseReverseError {
    pub fn into_app_error(self) -> AppError {
        AppError::provider_response_invalid(format!(
            "模型返回内容无法解析为标准结构化 JSON：{}",
            self.reason
        ))
        .with_details(self.reason)
        .with_raw_output(self.raw_text)
    }
}

/// Parses raw LLM response text into `ParsedReverseOutput`, mapping errors to `AppError`
/// while preserving the raw output in `AppError::raw_output` for UI recovery.
pub fn parse_reverse_output(raw_text: &str) -> AppResult<ParsedReverseOutput> {
    parse_reverse_output_detailed(raw_text).map_err(ParseReverseError::into_app_error)
}

/// Parses raw LLM response text with rich failure metadata (`ParseReverseError`).
pub fn parse_reverse_output_detailed(
    raw_text: &str,
) -> Result<ParsedReverseOutput, ParseReverseError> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Err(ParseReverseError {
            reason: "回复内容为空，未收到任何有效文本。".to_string(),
            raw_text: raw_text.to_string(),
        });
    }

    // Strip UTF-8 BOM if present
    let without_bom = trimmed.trim_start_matches('\u{feff}').trim();

    // Candidate extraction order:
    // 1. Markdown fenced JSON block(s) if present
    // 2. All balanced top-level `{ ... }` objects in the full text
    // 3. Entire unwrapped text as-is
    let mut candidates: Vec<String> = Vec::new();
    for block in extract_fenced_blocks(without_bom) {
        let objs = extract_all_json_objects(&block);
        if objs.is_empty() {
            candidates.push(block);
        } else {
            for obj in objs {
                if !candidates.contains(&obj) {
                    candidates.push(obj);
                }
            }
        }
    }
    for obj in extract_all_json_objects(without_bom) {
        if !candidates.contains(&obj) {
            candidates.push(obj);
        }
    }
    if candidates.is_empty() {
        candidates.push(without_bom.to_string());
    }

    let mut last_json_err: Option<String> = None;
    let mut parsed_value: Option<Value> = None;

    for candidate in &candidates {
        match serde_json::from_str::<Value>(candidate) {
            Ok(val) if val.is_object() => {
                parsed_value = Some(val);
                break;
            }
            Ok(_) => {
                last_json_err = Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
            }
            Err(first_err) => {
                let repaired = repair_trailing_commas(candidate);
                match serde_json::from_str::<Value>(&repaired) {
                    Ok(val) if val.is_object() => {
                        parsed_value = Some(val);
                        break;
                    }
                    Ok(_) => {
                        last_json_err =
                            Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
                    }
                    Err(second_err) => {
                        last_json_err = Some(format!(
                            "JSON 语法错误（{}；修复尾逗号后仍失败：{}）",
                            first_err, second_err
                        ));
                    }
                }
            }
        }
    }

    let value = match parsed_value {
        Some(v) => v,
        None => {
            let reason = last_json_err.unwrap_or_else(|| {
                "未能在回复中找到完整的 JSON 对象 `{...}`，请确认回复未截断。".to_string()
            });
            return Err(ParseReverseError {
                reason,
                raw_text: raw_text.to_string(),
            });
        }
    };

    let obj = value.as_object().ok_or_else(|| ParseReverseError {
        reason: "JSON 根节点必须是对象（`{...}`）。".to_string(),
        raw_text: raw_text.to_string(),
    })?;

    build_parsed_output_from_object(obj).map_err(|reason| ParseReverseError {
        reason,
        raw_text: raw_text.to_string(),
    })
}

/// Extracts all Markdown fenced code blocks (` ```json ... ``` ` or ` ``` ... ``` `),
/// preferring blocks explicitly tagged with `json`.
pub fn extract_fenced_blocks(input: &str) -> Vec<String> {
    let mut json_blocks = Vec::new();
    let mut other_blocks = Vec::new();

    let mut rest = input;
    while let Some(start_idx) = rest.find("```") {
        let after_ticks = &rest[start_idx + 3..];
        let Some(newline_idx) = after_ticks.find('\n') else {
            break;
        };
        let lang = after_ticks[..newline_idx].trim().to_ascii_lowercase();
        let body_start = &after_ticks[newline_idx + 1..];
        let Some(end_idx) = body_start.find("```") else {
            // Unclosed fence — still collect the remainder in case output had a missing closing fence
            let content = body_start.trim();
            if !content.is_empty() {
                if lang == "json" || lang == "jsonc" {
                    json_blocks.push(content.to_string());
                } else {
                    other_blocks.push(content.to_string());
                }
            }
            break;
        };

        let content = body_start[..end_idx].trim();
        if !content.is_empty() {
            if lang == "json" || lang == "jsonc" {
                json_blocks.push(content.to_string());
            } else {
                other_blocks.push(content.to_string());
            }
        }
        rest = &body_start[end_idx + 3..];
    }

    json_blocks.extend(other_blocks);
    json_blocks
}

/// Extracts the first balanced top-level `{ ... }` JSON object from arbitrary text,
/// accurately skipping braces inside quoted JSON strings and handling escape sequences.
pub fn extract_first_json_object(input: &str) -> Option<String> {
    extract_all_json_objects(input).into_iter().next()
}

/// Extracts all balanced top-level `{ ... }` JSON object candidates in order,
/// accurately skipping braces inside quoted JSON strings and handling escape sequences.
pub fn extract_all_json_objects(input: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut start_byte: Option<usize> = None;
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;

    for (byte_idx, ch) in input.char_indices() {
        if start_byte.is_none() {
            if ch == '{' {
                start_byte = Some(byte_idx);
                depth = 1;
                in_string = false;
                escaped = false;
            }
            continue;
        }

        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(start) = start_byte.take() {
                        let end_byte = byte_idx + ch.len_utf8();
                        results.push(input[start..end_byte].to_string());
                    }
                }
            }
            _ => {}
        }
    }

    results
}

/// Repairs trailing commas before `}` or `]` strictly outside double-quoted JSON strings.
/// Commas inside string literals are preserved verbatim.
pub fn repair_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(input.len());

    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < len {
        let ch = chars[i];
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }

        if ch == ',' {
            let mut lookahead = i + 1;
            while lookahead < len && chars[lookahead].is_whitespace() {
                lookahead += 1;
            }
            if lookahead < len && (chars[lookahead] == '}' || chars[lookahead] == ']') {
                // Skip this trailing comma
                i += 1;
                continue;
            }
        }

        out.push(ch);
        i += 1;
    }

    out
}

fn build_parsed_output_from_object(obj: &Map<String, Value>) -> Result<ParsedReverseOutput, String> {
    let mut prompt_en = pick_string(
        obj,
        &[
            "promptEn",
            "prompt_en",
            "englishPrompt",
            "english_prompt",
            "prompt",
        ],
    )
    .unwrap_or_default();

    let mut prompt_zh = pick_string(
        obj,
        &["promptZh", "prompt_zh", "chinesePrompt", "chinese_prompt"],
    )
    .unwrap_or_default();

    if prompt_en.is_empty() && prompt_zh.is_empty() {
        return Err("缺少核心提示词字段 `promptEn` 与 `promptZh`，至少需包含其中一项。".to_string());
    }

    if prompt_en.is_empty() {
        prompt_en = prompt_zh.clone();
    } else if prompt_zh.is_empty() {
        prompt_zh = prompt_en.clone();
    }

    let negative_prompt = pick_string(
        obj,
        &["negativePrompt", "negative_prompt", "negative", "negPrompt"],
    )
    .unwrap_or_default();

    let title = pick_string(obj, &["title", "name", "sceneTitle", "scene_title"])
        .unwrap_or_else(|| derive_fallback_title(&prompt_zh, &prompt_en));

    let structured_obj = pick_object(
        obj,
        &["structuredTags", "structured_tags", "structured", "details"],
    );

    let structured_tags = match structured_obj {
        Some(map) => ReverseStructuredTags {
            subject: pick_string(map, &["subject", "mainSubject", "main_subject"]),
            style: pick_string(map, &["style", "artStyle", "art_style"]),
            composition: pick_string(map, &["composition", "framing"]),
            lighting: pick_string(map, &["lighting", "light"]),
            color: pick_string(map, &["color", "colour", "colorPalette", "color_palette"]),
            camera_motion: pick_string(
                map,
                &[
                    "cameraMotion",
                    "camera_motion",
                    "camera",
                    "lens",
                    "cameraLens",
                    "camera_lens",
                ],
            ),
            quality: pick_string(map, &["quality", "detail", "renderQuality", "render_quality"]),
            material: pick_string(map, &["material", "materials", "texture", "surface"]),
            mood: pick_string(map, &["mood", "atmosphere", "tone"]),
            environment: pick_string(map, &["environment", "background", "setting", "scene"]),
        },
        None => ReverseStructuredTags::default(),
    };

    let presets_obj = pick_object(
        obj,
        &["targetPresets", "target_presets", "presets", "modelPresets"],
    );

    let target_presets = match presets_obj {
        Some(map) => ReverseTargetPresets {
            midjourney: pick_string(map, &["midjourney", "mj", "midjourneyPrompt"])
                .or_else(|| Some(prompt_en.clone())),
            stable_diffusion: pick_string(
                map,
                &[
                    "stableDiffusion",
                    "stable_diffusion",
                    "sd",
                    "flux",
                    "sdPrompt",
                ],
            )
            .or_else(|| Some(prompt_en.clone())),
            sora: pick_string(
                map,
                &["sora", "videoSora", "video_sora", "soraPrompt", "video"],
            )
            .or_else(|| Some(prompt_en.clone())),
            veo: pick_string(map, &["veo", "videoVeo", "video_veo", "runway", "veoPrompt"])
                .or_else(|| Some(prompt_en.clone())),
        },
        None => ReverseTargetPresets {
            midjourney: Some(prompt_en.clone()),
            stable_diffusion: Some(prompt_en.clone()),
            sora: Some(prompt_en.clone()),
            veo: Some(prompt_en.clone()),
        },
    };

    let target_model = pick_string(
        obj,
        &["targetModel", "target_model", "recommendedModel", "model"],
    )
    .unwrap_or_else(|| "Midjourney v6.1 / Flux.1".to_string());

    let tags = extract_tags(obj);

    Ok(ParsedReverseOutput {
        title,
        target_model,
        prompt_en,
        prompt_zh,
        negative_prompt,
        structured_tags,
        target_presets,
        tags,
    })
}

fn pick_value<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    for &key in keys {
        if let Some(val) = obj.get(key) {
            if !val.is_null() {
                return Some(val);
            }
        }
    }
    // Case-insensitive fallback (handles minor casing typos like `PromptEn` or `StructuredTags`)
    for &key in keys {
        let lower_target = key.to_ascii_lowercase();
        for (actual_key, val) in obj {
            if !val.is_null() && actual_key.to_ascii_lowercase() == lower_target {
                return Some(val);
            }
        }
    }
    None
}

fn pick_string(obj: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    let val = pick_value(obj, keys)?;
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Array(items) => {
            let joined = items
                .iter()
                .filter_map(|item| item.as_str().map(str::trim))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if joined.is_empty() {
                None
            } else {
                Some(joined)
            }
        }
        _ => None,
    }
}

fn pick_object<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Map<String, Value>> {
    pick_value(obj, keys)?.as_object()
}

fn extract_tags(obj: &Map<String, Value>) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    if let Some(val) = pick_value(obj, &["tags", "keywords", "labels"]) {
        match val {
            Value::Array(arr) => {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        let t = s.trim();
                        if !t.is_empty() && !tags.iter().any(|existing| existing == t) {
                            tags.push(t.to_string());
                        }
                    }
                }
            }
            Value::String(raw) => {
                for part in raw.split([',', '，', '、', ';', '；']) {
                    let t = part.trim();
                    if !t.is_empty() && !tags.iter().any(|existing| existing == t) {
                        tags.push(t.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    tags.truncate(12);
    tags
}

fn derive_fallback_title(prompt_zh: &str, prompt_en: &str) -> String {
    let source = if !prompt_zh.trim().is_empty() {
        prompt_zh.trim()
    } else {
        prompt_en.trim()
    };
    let first_segment = source
        .split(['\n', '。', '.', '，', ','])
        .next()
        .unwrap_or(source)
        .trim();
    let chars: Vec<char> = first_segment.chars().collect();
    if chars.len() <= 24 {
        if first_segment.is_empty() {
            "反推提示词结果".to_string()
        } else {
            first_segment.to_string()
        }
    } else {
        let truncated: String = chars.into_iter().take(24).collect();
        format!("{truncated}…")
    }
}

/// Parses raw LLM output for manual knowledge-base organization into `OrganizeResult`,
/// preserving sanitized `raw_output` on parse failure.
pub fn parse_organize_output(
    raw_text: &str,
    existing_categories: &[String],
    existing_tags: &[String],
    fallback_kind: KnowledgeItemKind,
) -> AppResult<OrganizeResult> {
    parse_organize_output_detailed(raw_text, existing_categories, existing_tags, fallback_kind)
        .map_err(ParseReverseError::into_app_error)
}

/// Parses raw LLM organization text with detailed failure info (`ParseReverseError`).
pub fn parse_organize_output_detailed(
    raw_text: &str,
    existing_categories: &[String],
    existing_tags: &[String],
    fallback_kind: KnowledgeItemKind,
) -> Result<OrganizeResult, ParseReverseError> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Err(ParseReverseError {
            reason: "整理回复内容为空，未收到任何有效文本。".to_string(),
            raw_text: raw_text.to_string(),
        });
    }

    let without_bom = trimmed.trim_start_matches('\u{feff}').trim();
    let mut candidates: Vec<String> = Vec::new();
    for block in extract_fenced_blocks(without_bom) {
        let objs = extract_all_json_objects(&block);
        if objs.is_empty() {
            candidates.push(block);
        } else {
            for obj in objs {
                if !candidates.contains(&obj) {
                    candidates.push(obj);
                }
            }
        }
    }
    for obj in extract_all_json_objects(without_bom) {
        if !candidates.contains(&obj) {
            candidates.push(obj);
        }
    }
    if candidates.is_empty() {
        candidates.push(without_bom.to_string());
    }

    let mut last_json_err: Option<String> = None;
    let mut parsed_value: Option<Value> = None;

    for candidate in &candidates {
        match serde_json::from_str::<Value>(candidate) {
            Ok(val) if val.is_object() => {
                parsed_value = Some(val);
                break;
            }
            Ok(_) => {
                last_json_err = Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
            }
            Err(first_err) => {
                let repaired = repair_trailing_commas(candidate);
                match serde_json::from_str::<Value>(&repaired) {
                    Ok(val) if val.is_object() => {
                        parsed_value = Some(val);
                        break;
                    }
                    Ok(_) => {
                        last_json_err =
                            Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
                    }
                    Err(second_err) => {
                        last_json_err = Some(format!(
                            "JSON 语法错误（{}；修复尾逗号后仍失败：{}）",
                            first_err, second_err
                        ));
                    }
                }
            }
        }
    }

    let value = match parsed_value {
        Some(v) => v,
        None => {
            let reason = last_json_err.unwrap_or_else(|| {
                "未能在回复中找到完整的整理 JSON 对象 `{...}`，请确认回复未截断。".to_string()
            });
            return Err(ParseReverseError {
                reason,
                raw_text: raw_text.to_string(),
            });
        }
    };

    let obj = value.as_object().ok_or_else(|| ParseReverseError {
        reason: "整理结果 JSON 根节点必须是对象（`{...}`）。".to_string(),
        raw_text: raw_text.to_string(),
    })?;

    build_organize_result_from_object(obj, existing_categories, existing_tags, fallback_kind)
        .map_err(|reason| ParseReverseError {
            reason,
            raw_text: raw_text.to_string(),
        })
}

/// Constrains any model-proposed category name strictly to `existing_categories`,
/// falling back to `"随想待办"` / `"灵感碎片"` / first available category (NEVER invents new categories).
pub fn resolve_existing_category_name(
    candidate: Option<&str>,
    existing_categories: &[String],
) -> String {
    if existing_categories.is_empty() {
        return candidate
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("随想待办")
            .to_string();
    }

    if let Some(raw) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(exact) = existing_categories.iter().find(|c| c.as_str() == raw) {
            return exact.clone();
        }
        if let Some(ci) = existing_categories
            .iter()
            .find(|c| c.eq_ignore_ascii_case(raw))
        {
            return ci.clone();
        }
        // Tolerate minor substring match (e.g. "技术开发" -> "技术与开发")
        if let Some(sub) = existing_categories
            .iter()
            .find(|c| c.contains(raw) || raw.contains(c.as_str()))
        {
            return sub.clone();
        }
    }

    for fallback in ["随想待办", "灵感碎片"] {
        if let Some(found) = existing_categories.iter().find(|c| c.as_str() == fallback) {
            return found.clone();
        }
    }

    existing_categories[0].clone()
}

fn build_organize_result_from_object(
    obj: &Map<String, Value>,
    existing_categories: &[String],
    existing_tags: &[String],
    fallback_kind: KnowledgeItemKind,
) -> Result<OrganizeResult, String> {
    let mut title = pick_string(obj, &["title", "name", "headline"]).unwrap_or_default();
    let mut summary = pick_string(
        obj,
        &["summary", "abstract", "description", "digest", "tldr"],
    )
    .unwrap_or_default();

    if title.is_empty() && summary.is_empty() {
        return Err("整理 JSON 缺少核心字段 `title` 与 `summary`，至少需包含其中一项。".to_string());
    }

    if title.is_empty() {
        title = derive_fallback_title(&summary, "");
    } else if summary.is_empty() {
        summary = title.clone();
    }

    let raw_category = pick_string(
        obj,
        &["categoryName", "category_name", "category", "folder"],
    );
    let category_name = resolve_existing_category_name(raw_category.as_deref(), existing_categories);

    let raw_tags = extract_tags(obj);
    let mut tags: Vec<String> = Vec::new();
    for raw_tag in raw_tags {
        let canonical = existing_tags
            .iter()
            .find(|existing| existing.eq_ignore_ascii_case(&raw_tag))
            .cloned()
            .unwrap_or(raw_tag);
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(&canonical)) {
            tags.push(canonical);
        }
        if tags.len() >= 6 {
            break;
        }
    }

    let suggested_kind = pick_string(obj, &["suggestedKind", "suggested_kind", "kind", "type"])
        .and_then(|s| parse_knowledge_kind_alias(&s))
        .unwrap_or(fallback_kind);

    Ok(OrganizeResult {
        title,
        summary,
        category_name,
        tags,
        suggested_kind,
    })
}

fn parse_knowledge_kind_alias(raw: &str) -> Option<KnowledgeItemKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "note" | "text" | "memo" | "idea" => Some(KnowledgeItemKind::Note),
        "link" | "url" | "article" | "bookmark" => Some(KnowledgeItemKind::Link),
        "image" | "photo" | "picture" => Some(KnowledgeItemKind::Image),
        "video" | "clip" => Some(KnowledgeItemKind::Video),
        "prompt" | "prompts" => Some(KnowledgeItemKind::Prompt),
        "mixed" | "hybrid" => Some(KnowledgeItemKind::Mixed),
        _ => None,
    }
}

// ============================================================================
// Custom Boards & Series Maps AI Output Parsers (Tolerant & Security-Sanitized)
// ============================================================================

const BOARD_COLOR_PALETTE: &[&str] = &[
    "#6366f1", "#0ea5e9", "#10b981", "#f59e0b", "#ec4899", "#8b5cf6", "#14b8a6", "#f97316",
    "#64748b", "#ef4444",
];

/// Validates that a URL value strictly uses `http://` or `https://` scheme (no `javascript:`,
/// `file:`, `data:`, `vbscript:`, etc.) and returns its normalized string form.
pub fn sanitize_safe_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = reqwest::Url::parse(trimmed).ok()?;
    if matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some() {
        Some(parsed.to_string())
    } else {
        None
    }
}

fn extract_json_object_from_raw(
    raw_text: &str,
    empty_msg: &str,
    missing_msg: &str,
) -> Result<Value, ParseReverseError> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Err(ParseReverseError {
            reason: empty_msg.to_string(),
            raw_text: raw_text.to_string(),
        });
    }

    let without_bom = trimmed.trim_start_matches('\u{feff}').trim();
    let mut candidates: Vec<String> = Vec::new();
    for block in extract_fenced_blocks(without_bom) {
        let objs = extract_all_json_objects(&block);
        if objs.is_empty() {
            candidates.push(block);
        } else {
            for obj in objs {
                if !candidates.contains(&obj) {
                    candidates.push(obj);
                }
            }
        }
    }
    for obj in extract_all_json_objects(without_bom) {
        if !candidates.contains(&obj) {
            candidates.push(obj);
        }
    }
    if candidates.is_empty() {
        candidates.push(without_bom.to_string());
    }

    let mut last_json_err: Option<String> = None;
    for candidate in &candidates {
        match serde_json::from_str::<Value>(candidate) {
            Ok(val) if val.is_object() => return Ok(val),
            Ok(_) => {
                last_json_err = Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
            }
            Err(first_err) => {
                let repaired = repair_trailing_commas(candidate);
                match serde_json::from_str::<Value>(&repaired) {
                    Ok(val) if val.is_object() => return Ok(val),
                    Ok(_) => {
                        last_json_err =
                            Some("JSON 根节点不是对象（需要 `{...}` 结构）".to_string());
                    }
                    Err(second_err) => {
                        last_json_err = Some(format!(
                            "JSON 语法错误（{}；修复尾逗号后仍失败：{}）",
                            first_err, second_err
                        ));
                    }
                }
            }
        }
    }

    Err(ParseReverseError {
        reason: last_json_err.unwrap_or_else(|| missing_msg.to_string()),
        raw_text: raw_text.to_string(),
    })
}

/// Parses raw LLM output for AI Board Schema generation into `GeneratedBoardSchema`.
/// Normalizes all 8 `BoardFieldType` variants, guarantees valid colors/options/primary flags,
/// strips unsafe URLs, and preserves `raw_output` on parse failure.
pub fn parse_board_schema_output(raw_text: &str) -> AppResult<GeneratedBoardSchema> {
    parse_board_schema_output_detailed(raw_text).map_err(ParseReverseError::into_app_error)
}

/// Detailed variant of `parse_board_schema_output` preserving `ParseReverseError`.
pub fn parse_board_schema_output_detailed(
    raw_text: &str,
) -> Result<GeneratedBoardSchema, ParseReverseError> {
    let value = extract_json_object_from_raw(
        raw_text,
        "面板结构回复为空，未收到任何有效文本。",
        "未能在回复中找到完整的面板结构 JSON 对象 `{...}`，请确认回复未截断。",
    )?;

    let obj = value.as_object().ok_or_else(|| ParseReverseError {
        reason: "面板结构 JSON 根节点必须是对象（`{...}`）。".to_string(),
        raw_text: raw_text.to_string(),
    })?;

    build_board_schema_from_object(obj).map_err(|reason| ParseReverseError {
        reason,
        raw_text: raw_text.to_string(),
    })
}

/// Parses raw LLM output for AI Series Map Draft generation into `GeneratedBoardMapDraft`.
/// Drops dangling edges and self-loops, validates `group_temp_id`, sanitizes `Url` values,
/// matches `existing_item_id` against `existing_items`, and preserves `raw_output` on failure.
pub fn parse_board_map_output(
    raw_text: &str,
    existing_items: &[BoardItem],
    board_fields: &[BoardFieldDef],
) -> AppResult<GeneratedBoardMapDraft> {
    parse_board_map_output_detailed(raw_text, existing_items, board_fields)
        .map_err(ParseReverseError::into_app_error)
}

/// Detailed variant of `parse_board_map_output` preserving `ParseReverseError`.
pub fn parse_board_map_output_detailed(
    raw_text: &str,
    existing_items: &[BoardItem],
    board_fields: &[BoardFieldDef],
) -> Result<GeneratedBoardMapDraft, ParseReverseError> {
    let value = extract_json_object_from_raw(
        raw_text,
        "系列导图回复为空，未收到任何有效文本。",
        "未能在回复中找到完整的系列导图 JSON 对象 `{...}`，请确认回复未截断。",
    )?;

    let obj = value.as_object().ok_or_else(|| ParseReverseError {
        reason: "系列导图 JSON 根节点必须是对象（`{...}`）。".to_string(),
        raw_text: raw_text.to_string(),
    })?;

    let mut draft =
        build_board_map_from_object(obj, board_fields).map_err(|reason| ParseReverseError {
            reason,
            raw_text: raw_text.to_string(),
        })?;
    enrich_map_draft_existing_item_hints(&mut draft, existing_items);
    Ok(draft)
}

/// Populates or validates `existing_item_id` on every item node in a `GeneratedBoardMapDraft`
/// by comparing against existing items in the target board (exact ID validation + case-insensitive
/// trimmed title matching).
pub fn enrich_map_draft_existing_item_hints(
    draft: &mut GeneratedBoardMapDraft,
    existing_items: &[BoardItem],
) {
    if existing_items.is_empty() {
        for item in &mut draft.items {
            item.existing_item_id = None;
        }
        return;
    }

    let valid_ids: HashSet<&str> = existing_items.iter().map(|i| i.id.as_str()).collect();
    let mut id_by_norm_title: HashMap<String, String> = HashMap::new();
    for existing in existing_items {
        let key = normalize_title_for_match(&existing.title);
        if !key.is_empty() {
            id_by_norm_title
                .entry(key)
                .or_insert_with(|| existing.id.clone());
        }
    }

    for node in &mut draft.items {
        if let Some(existing_id) = node
            .existing_item_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        {
            if valid_ids.contains(existing_id) {
                node.existing_item_id = Some(existing_id.to_string());
                continue;
            }
            node.existing_item_id = None;
        }

        let norm = normalize_title_for_match(&node.title);
        if let Some(matched_id) = id_by_norm_title.get(&norm) {
            node.existing_item_id = Some(matched_id.clone());
        }
    }
}

fn normalize_title_for_match(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn normalize_hex_color(raw: Option<&str>, fallback: &str) -> String {
    let Some(candidate) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.to_string();
    };
    let hex = candidate.strip_prefix('#').unwrap_or(candidate);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_ascii_lowercase())
    } else if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut expanded = String::with_capacity(7);
        expanded.push('#');
        for ch in hex.chars() {
            let lower = ch.to_ascii_lowercase();
            expanded.push(lower);
            expanded.push(lower);
        }
        expanded
    } else {
        fallback.to_string()
    }
}

fn slugify_field_id(raw: &str, fallback_index: usize) -> String {
    let mut slug = String::new();
    let mut prev_underscore = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if matches!(ch, '_' | '-' | ' ' | '.') && !slug.is_empty() && !prev_underscore {
            slug.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = slug.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("field_{}", fallback_index + 1)
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn parse_board_view_mode(raw: Option<&str>) -> BoardViewMode {
    match raw.map(str::trim).unwrap_or("").to_ascii_lowercase().as_str() {
        "table" | "list" | "grid_table" => BoardViewMode::Table,
        "map" | "graph" | "canvas" | "mindmap" | "flow" => BoardViewMode::Map,
        _ => BoardViewMode::Cards,
    }
}

fn parse_board_field_type(raw: Option<&str>) -> BoardFieldType {
    match raw.map(str::trim).unwrap_or("").to_ascii_lowercase().as_str() {
        "select" | "single_select" | "singleselect" | "dropdown" | "enum" | "status" => {
            BoardFieldType::Select
        }
        "counter" | "count" | "number" | "num" | "integer" | "int" | "progress" => {
            BoardFieldType::Counter
        }
        "rating" | "rate" | "score" | "stars" | "star" => BoardFieldType::Rating,
        "multiselect" | "multi_select" | "tags" | "checkboxes" | "labels" => {
            BoardFieldType::Multiselect
        }
        "date" | "datetime" | "time" | "day" => BoardFieldType::Date,
        "textarea" | "long_text" | "longtext" | "multiline" | "markdown" | "note" | "notes" => {
            BoardFieldType::Textarea
        }
        "url" | "link" | "website" | "href" | "uri" => BoardFieldType::Url,
        _ => BoardFieldType::Text,
    }
}

fn pick_bool(obj: &Map<String, Value>, keys: &[&str]) -> Option<bool> {
    let val = pick_value(obj, keys)?;
    match val {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Some(true),
            "false" | "0" | "no" => Some(false),
            _ => None,
        },
        Value::Number(n) => n.as_i64().map(|v| v != 0),
        _ => None,
    }
}

fn pick_i64(obj: &Map<String, Value>, keys: &[&str]) -> Option<i64> {
    let val = pick_value(obj, keys)?;
    match val {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn parse_select_options(raw_opts: Option<&Value>) -> Vec<BoardSelectOption> {
    let Some(Value::Array(arr)) = raw_opts else {
        return Vec::new();
    };
    let mut result: Vec<BoardSelectOption> = Vec::new();
    let mut seen_values: HashSet<String> = HashSet::new();

    for (idx, item) in arr.iter().enumerate() {
        let palette_fallback = BOARD_COLOR_PALETTE[idx % BOARD_COLOR_PALETTE.len()];
        let (value, label, color) = match item {
            Value::Object(map) => {
                let label = pick_string(map, &["label", "name", "title", "text"]);
                let value = pick_string(map, &["value", "id", "key"]).or_else(|| label.clone());
                let Some(val_str) = value else {
                    continue;
                };
                let lbl_str = label.unwrap_or_else(|| val_str.clone());
                let col_str = normalize_hex_color(
                    pick_string(map, &["color", "colour", "hex"]).as_deref(),
                    palette_fallback,
                );
                (val_str, lbl_str, col_str)
            }
            Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    continue;
                }
                (
                    trimmed.to_string(),
                    trimmed.to_string(),
                    palette_fallback.to_string(),
                )
            }
            _ => continue,
        };

        let norm_val = value.trim().to_string();
        if norm_val.is_empty() || !seen_values.insert(norm_val.to_ascii_lowercase()) {
            continue;
        }
        result.push(BoardSelectOption {
            value: norm_val,
            label: label.trim().to_string(),
            color,
        });
        if result.len() >= 20 {
            break;
        }
    }
    result
}

fn default_select_options() -> Vec<BoardSelectOption> {
    vec![
        BoardSelectOption {
            value: "planned".to_string(),
            label: "计划中".to_string(),
            color: "#64748b".to_string(),
        },
        BoardSelectOption {
            value: "in_progress".to_string(),
            label: "进行中".to_string(),
            color: "#f59e0b".to_string(),
        },
        BoardSelectOption {
            value: "completed".to_string(),
            label: "已完成".to_string(),
            color: "#10b981".to_string(),
        },
    ]
}

fn sanitize_field_values_map(
    raw_map: Option<&Map<String, Value>>,
    fields: &[BoardFieldDef],
    raw_id_alias: Option<&HashMap<String, String>>,
) -> HashMap<String, Value> {
    let Some(map) = raw_map else {
        return HashMap::new();
    };
    let field_by_id: HashMap<&str, &BoardFieldDef> =
        fields.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut sanitized: HashMap<String, Value> = HashMap::new();

    for (raw_key, val) in map {
        if val.is_null() {
            continue;
        }
        let target_key = raw_id_alias
            .and_then(|aliases| aliases.get(raw_key))
            .map(String::as_str)
            .unwrap_or(raw_key.as_str());

        if let Some(field_def) = field_by_id.get(target_key) {
            if let Some(clean_val) = sanitize_value_for_field(val, field_def) {
                sanitized.insert(field_def.id.clone(), clean_val);
            }
        } else if fields.is_empty() {
            // Best-effort sanitization when target board has no custom fields defined
            let key_lower = target_key.to_ascii_lowercase();
            if key_lower.contains("url") || key_lower.contains("link") || key_lower.contains("href")
            {
                if let Some(s) = val.as_str().and_then(sanitize_safe_http_url) {
                    sanitized.insert(target_key.to_string(), Value::String(s));
                }
            } else {
                sanitized.insert(target_key.to_string(), val.clone());
            }
        }
    }

    sanitized
}

fn sanitize_value_for_field(val: &Value, field: &BoardFieldDef) -> Option<Value> {
    match field.field_type {
        BoardFieldType::Url => {
            let s = val.as_str()?;
            sanitize_safe_http_url(s).map(Value::String)
        }
        BoardFieldType::Counter => {
            let num = match val {
                Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
                Value::String(s) => s.trim().parse::<i64>().ok(),
                _ => None,
            }?;
            let mut clamped = num.max(0);
            if let Some(max) = field.counter_max {
                clamped = clamped.min(i64::from(max));
            }
            Some(Value::Number(clamped.into()))
        }
        BoardFieldType::Rating => {
            let max_rating = f64::from(field.rating_max.unwrap_or(5).clamp(5, 10));
            let num = match val {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.trim().parse::<f64>().ok(),
                _ => None,
            }?;
            if !num.is_finite() {
                return None;
            }
            let clamped = (num.clamp(0.0, max_rating) * 2.0).round() / 2.0;
            serde_json::Number::from_f64(clamped).map(Value::Number)
        }
        BoardFieldType::Select => {
            let raw = val.as_str()?.trim();
            if raw.is_empty() {
                return None;
            }
            // Match option by value or label
            if let Some(opt) = field
                .options
                .iter()
                .find(|o| o.value.eq_ignore_ascii_case(raw) || o.label == raw)
            {
                Some(Value::String(opt.value.clone()))
            } else if field.options.is_empty() {
                Some(Value::String(raw.to_string()))
            } else {
                None
            }
        }
        BoardFieldType::Multiselect => {
            let mut items: Vec<String> = Vec::new();
            match val {
                Value::Array(arr) => {
                    for entry in arr {
                        if let Some(s) = entry.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                            let canonical = field
                                .options
                                .iter()
                                .find(|o| o.value.eq_ignore_ascii_case(s) || o.label == s)
                                .map(|o| o.value.clone())
                                .unwrap_or_else(|| s.to_string());
                            if !items.iter().any(|x| x.eq_ignore_ascii_case(&canonical)) {
                                items.push(canonical);
                            }
                        }
                    }
                }
                Value::String(raw) => {
                    for part in raw.split([',', '，', '、', ';']) {
                        let s = part.trim();
                        if !s.is_empty() {
                            let canonical = field
                                .options
                                .iter()
                                .find(|o| o.value.eq_ignore_ascii_case(s) || o.label == s)
                                .map(|o| o.value.clone())
                                .unwrap_or_else(|| s.to_string());
                            if !items.iter().any(|x| x.eq_ignore_ascii_case(&canonical)) {
                                items.push(canonical);
                            }
                        }
                    }
                }
                _ => return None,
            }
            items.truncate(16);
            Some(Value::Array(
                items.into_iter().map(Value::String).collect(),
            ))
        }
        BoardFieldType::Date | BoardFieldType::Text | BoardFieldType::Textarea => match val {
            Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(Value::String(trimmed.to_string()))
                }
            }
            Value::Number(n) => Some(Value::String(n.to_string())),
            _ => None,
        },
    }
}

fn build_board_schema_from_object(
    obj: &Map<String, Value>,
) -> Result<GeneratedBoardSchema, String> {
    let name = pick_string(obj, &["name", "boardName", "board_name", "title"])
        .ok_or_else(|| "面板结构 JSON 缺少必填字段 `name`（面板名称）。".to_string())?;
    let description =
        pick_string(obj, &["description", "summary", "desc"]).unwrap_or_default();
    let icon = pick_string(obj, &["icon", "iconName", "icon_name"])
        .filter(|s| s.chars().count() <= 32)
        .unwrap_or_else(|| "LayoutGrid".to_string());
    let color = normalize_hex_color(
        pick_string(obj, &["color", "themeColor", "theme_color"]).as_deref(),
        "#6366f1",
    );
    let default_view = parse_board_view_mode(
        pick_string(obj, &["defaultView", "default_view", "viewMode", "view_mode"]).as_deref(),
    );

    let raw_fields = pick_value(obj, &["fields", "columns", "fieldDefs", "field_defs"])
        .and_then(Value::as_array)
        .ok_or_else(|| "面板结构 JSON 缺少有效的 `fields` 字段数组。".to_string())?;

    let mut fields: Vec<BoardFieldDef> = Vec::new();
    let mut used_ids: HashSet<String> = HashSet::new();
    let mut raw_id_alias: HashMap<String, String> = HashMap::new();
    let mut has_primary_status = false;
    let mut has_primary_counter = false;

    for (idx, item) in raw_fields.iter().enumerate() {
        let Some(fobj) = item.as_object() else {
            continue;
        };
        let raw_id = pick_string(fobj, &["id", "key", "fieldId", "field_id"]);
        let field_name = pick_string(fobj, &["name", "label", "title"])
            .or_else(|| raw_id.clone())
            .unwrap_or_else(|| format!("字段 {}", idx + 1));

        let base_id = slugify_field_id(raw_id.as_deref().unwrap_or(&field_name), idx);
        let mut unique_id = base_id.clone();
        let mut suffix = 2usize;
        while !used_ids.insert(unique_id.clone()) {
            unique_id = format!("{base_id}_{suffix}");
            suffix += 1;
        }
        if let Some(orig) = raw_id {
            raw_id_alias.insert(orig, unique_id.clone());
        }
        raw_id_alias.insert(unique_id.clone(), unique_id.clone());

        let field_type = parse_board_field_type(
            pick_string(fobj, &["fieldType", "field_type", "type", "kind"]).as_deref(),
        );

        let options = match field_type {
            BoardFieldType::Select => {
                let parsed = parse_select_options(pick_value(fobj, &["options", "choices", "enum"]));
                if parsed.is_empty() {
                    default_select_options()
                } else {
                    parsed
                }
            }
            BoardFieldType::Multiselect => {
                parse_select_options(pick_value(fobj, &["options", "choices", "enum"]))
            }
            _ => Vec::new(),
        };

        let mut is_primary_status = field_type == BoardFieldType::Select
            && pick_bool(fobj, &["isPrimaryStatus", "is_primary_status"]).unwrap_or(false);
        if is_primary_status {
            if has_primary_status {
                is_primary_status = false;
            } else {
                has_primary_status = true;
            }
        }

        let mut is_primary_counter = field_type == BoardFieldType::Counter
            && pick_bool(fobj, &["isPrimaryCounter", "is_primary_counter"]).unwrap_or(false);
        if is_primary_counter {
            if has_primary_counter {
                is_primary_counter = false;
            } else {
                has_primary_counter = true;
            }
        }

        let counter_unit = if field_type == BoardFieldType::Counter {
            pick_string(fobj, &["counterUnit", "counter_unit", "unit"])
        } else {
            None
        };
        let counter_max = if field_type == BoardFieldType::Counter {
            pick_i64(fobj, &["counterMax", "counter_max", "max"])
                .filter(|&v| v > 0)
                .map(|v| v.min(i64::from(u32::MAX)) as u32)
        } else {
            None
        };
        let rating_max = if field_type == BoardFieldType::Rating {
            let raw_max = pick_i64(fobj, &["ratingMax", "rating_max", "max"]).unwrap_or(5);
            Some(if raw_max > 5 { 10 } else { 5 })
        } else {
            None
        };
        let placeholder = pick_string(fobj, &["placeholder", "hint"]);
        let show_on_card =
            pick_bool(fobj, &["showOnCard", "show_on_card"]).unwrap_or(idx < 4);
        let sort_order = pick_i64(fobj, &["sortOrder", "sort_order"])
            .map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .unwrap_or(idx as i32);

        fields.push(BoardFieldDef {
            id: unique_id,
            name: field_name,
            field_type,
            options,
            is_primary_status,
            is_primary_counter,
            counter_unit,
            counter_max,
            rating_max,
            placeholder,
            show_on_card,
            sort_order,
        });

        if fields.len() >= 20 {
            break;
        }
    }

    if fields.is_empty() {
        return Err("面板结构 JSON 的 `fields` 数组中未解析出任何有效自定义字段。".to_string());
    }

    // If model forgot `isPrimaryStatus: true` on an obvious status Select field, promote it
    if !has_primary_status {
        if let Some(status_field) = fields.iter_mut().find(|f| {
            f.field_type == BoardFieldType::Select
                && (f.id.contains("status")
                    || f.id.contains("state")
                    || f.name.contains("状态")
                    || f.name.contains("进度"))
        }) {
            status_field.is_primary_status = true;
        }
    }

    let mut sample_items: Vec<GeneratedBoardSampleItem> = Vec::new();
    if let Some(Value::Array(raw_samples)) =
        pick_value(obj, &["sampleItems", "sample_items", "samples", "items"])
    {
        for sample_val in raw_samples {
            let Some(sobj) = sample_val.as_object() else {
                continue;
            };
            let Some(title) = pick_string(sobj, &["title", "name"]) else {
                continue;
            };
            let subtitle = pick_string(sobj, &["subtitle", "subTitle", "sub_title"]);
            let summary = pick_string(sobj, &["summary", "description", "note", "notes"]);
            let field_values = sanitize_field_values_map(
                pick_object(sobj, &["fieldValues", "field_values", "fields", "values"]),
                &fields,
                Some(&raw_id_alias),
            );
            let tags = extract_tags(sobj);

            sample_items.push(GeneratedBoardSampleItem {
                title,
                subtitle,
                summary,
                field_values,
                tags,
            });
            if sample_items.len() >= 12 {
                break;
            }
        }
    }

    Ok(GeneratedBoardSchema {
        name,
        description,
        icon,
        color,
        default_view,
        fields,
        sample_items,
    })
}

fn parse_map_direction(raw: Option<&str>) -> BoardMapDirection {
    match raw.map(str::trim).unwrap_or("").to_ascii_uppercase().as_str() {
        "TB" | "VERTICAL" | "TOP_BOTTOM" | "TOP_TO_BOTTOM" | "TD" => BoardMapDirection::Tb,
        _ => BoardMapDirection::Lr,
    }
}

fn parse_map_edge_type(raw: Option<&str>) -> BoardMapEdgeType {
    match raw.map(str::trim).unwrap_or("").to_ascii_lowercase().as_str() {
        "sequel" | "next" | "continuation" | "续集" | "正统续集" => BoardMapEdgeType::Sequel,
        "prequel" | "before" | "前传" => BoardMapEdgeType::Prequel,
        "spinoff" | "spin_off" | "spin-off" | "side_story" | "衍生" | "外传" | "番外" => {
            BoardMapEdgeType::Spinoff
        }
        "order" | "timeline" | "chronological" | "sequence" | "顺序" | "推荐顺序" | "观看顺序" => {
            BoardMapEdgeType::Order
        }
        "custom" | "other" | "自定义" => BoardMapEdgeType::Custom,
        _ => BoardMapEdgeType::Related,
    }
}

fn default_edge_label(edge_type: BoardMapEdgeType) -> &'static str {
    match edge_type {
        BoardMapEdgeType::Sequel => "续集",
        BoardMapEdgeType::Prequel => "前传",
        BoardMapEdgeType::Spinoff => "衍生",
        BoardMapEdgeType::Order => "推荐顺序",
        BoardMapEdgeType::Related => "相关",
        BoardMapEdgeType::Custom => "",
    }
}

fn alloc_unique_temp_id(
    raw: Option<String>,
    prefix: &str,
    index: usize,
    all_node_ids: &mut HashSet<String>,
) -> String {
    let base = raw
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{prefix}-{}", index + 1));

    if all_node_ids.insert(base.clone()) {
        return base;
    }

    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if all_node_ids.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

fn build_board_map_from_object(
    obj: &Map<String, Value>,
    board_fields: &[BoardFieldDef],
) -> Result<GeneratedBoardMapDraft, String> {
    let mut all_node_ids: HashSet<String> = HashSet::new();
    let mut group_ids: HashSet<String> = HashSet::new();

    let mut groups: Vec<GeneratedBoardMapGroup> = Vec::new();
    if let Some(Value::Array(raw_groups)) = pick_value(obj, &["groups", "phases", "clusters"]) {
        for (idx, gval) in raw_groups.iter().enumerate() {
            let Some(gobj) = gval.as_object() else {
                continue;
            };
            let Some(label) = pick_string(gobj, &["label", "name", "title"]) else {
                continue;
            };
            let raw_id = pick_string(gobj, &["tempId", "temp_id", "id"]);
            let temp_id = alloc_unique_temp_id(raw_id, "grp", idx, &mut all_node_ids);
            group_ids.insert(temp_id.clone());

            let palette_fallback = BOARD_COLOR_PALETTE[idx % BOARD_COLOR_PALETTE.len()];
            let color = Some(normalize_hex_color(
                pick_string(gobj, &["color", "colour", "hex"]).as_deref(),
                palette_fallback,
            ));

            groups.push(GeneratedBoardMapGroup {
                temp_id,
                label,
                color,
            });
            if groups.len() >= 24 {
                break;
            }
        }
    }

    let mut items: Vec<GeneratedBoardMapItemNode> = Vec::new();
    if let Some(Value::Array(raw_items)) = pick_value(obj, &["items", "nodes", "works", "entries"])
    {
        for (idx, ival) in raw_items.iter().enumerate() {
            let Some(iobj) = ival.as_object() else {
                continue;
            };
            let Some(title) = pick_string(iobj, &["title", "name", "label"]) else {
                continue;
            };
            let raw_id = pick_string(iobj, &["tempId", "temp_id", "id"]);
            let temp_id = alloc_unique_temp_id(raw_id, "item", idx, &mut all_node_ids);

            let existing_item_id = pick_string(iobj, &["existingItemId", "existing_item_id"]);
            let subtitle = pick_string(iobj, &["subtitle", "subTitle", "sub_title"]);
            let summary = pick_string(iobj, &["summary", "description", "note", "notes"]);
            let field_values = sanitize_field_values_map(
                pick_object(iobj, &["fieldValues", "field_values", "fields", "values"]),
                board_fields,
                None,
            );
            let tags = extract_tags(iobj);
            let group_temp_id = pick_string(
                iobj,
                &["groupTempId", "group_temp_id", "parentGroupTempId", "groupId", "group_id"],
            )
            .filter(|gid| group_ids.contains(gid));
            let order_index = pick_i64(iobj, &["orderIndex", "order_index", "order"])
                .map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
                .unwrap_or(idx as i32);

            items.push(GeneratedBoardMapItemNode {
                temp_id,
                existing_item_id,
                title,
                subtitle,
                summary,
                field_values: if field_values.is_empty() {
                    None
                } else {
                    Some(field_values)
                },
                tags: if tags.is_empty() { None } else { Some(tags) },
                group_temp_id,
                order_index: Some(order_index),
            });
            if items.len() >= 60 {
                break;
            }
        }
    }

    let mut notes: Vec<GeneratedBoardMapNoteNode> = Vec::new();
    if let Some(Value::Array(raw_notes)) = pick_value(obj, &["notes", "stickies", "annotations"]) {
        for (idx, nval) in raw_notes.iter().enumerate() {
            let Some(nobj) = nval.as_object() else {
                continue;
            };
            let label = pick_string(nobj, &["label", "title", "name"]).unwrap_or_default();
            let note_text = pick_string(
                nobj,
                &["noteText", "note_text", "text", "content", "body", "description"],
            )
            .unwrap_or_default();
            if label.is_empty() && note_text.is_empty() {
                continue;
            }
            let raw_id = pick_string(nobj, &["tempId", "temp_id", "id"]);
            let temp_id = alloc_unique_temp_id(raw_id, "note", idx, &mut all_node_ids);
            let color = Some(normalize_hex_color(
                pick_string(nobj, &["color", "colour", "hex"]).as_deref(),
                "#fef3c7",
            ));
            let group_temp_id = pick_string(
                nobj,
                &["groupTempId", "group_temp_id", "parentGroupTempId", "groupId", "group_id"],
            )
            .filter(|gid| group_ids.contains(gid));

            let final_label = if label.is_empty() {
                "导图备注".to_string()
            } else {
                label
            };
            let final_note_text = if note_text.is_empty() {
                final_label.clone()
            } else {
                note_text
            };

            notes.push(GeneratedBoardMapNoteNode {
                temp_id,
                label: final_label,
                note_text: final_note_text,
                color,
                group_temp_id,
            });
            if notes.len() >= 24 {
                break;
            }
        }
    }

    if groups.is_empty() && items.is_empty() && notes.is_empty() {
        return Err(
            "系列导图 JSON 未包含任何有效的分组、条目或备注节点，请确认返回结构完整。"
                .to_string(),
        );
    }

    let name = pick_string(obj, &["name", "mapName", "map_name", "title"])
        .unwrap_or_else(|| "AI 系列导图".to_string());
    let description =
        pick_string(obj, &["description", "summary", "desc"]).unwrap_or_default();
    let direction = parse_map_direction(
        pick_string(obj, &["direction", "layoutDirection", "layout_direction"]).as_deref(),
    );

    // Parse & strictly validate edges: drop any dangling edge or self-loop
    let mut edges: Vec<GeneratedBoardMapEdge> = Vec::new();
    let mut seen_edges: HashSet<(String, String, String)> = HashSet::new();
    if let Some(Value::Array(raw_edges)) = pick_value(obj, &["edges", "links", "relations"]) {
        for eval in raw_edges {
            let Some(eobj) = eval.as_object() else {
                continue;
            };
            let Some(source) = pick_string(
                eobj,
                &["sourceTempId", "source_temp_id", "source", "from", "fromTempId"],
            ) else {
                continue;
            };
            let Some(target) = pick_string(
                eobj,
                &["targetTempId", "target_temp_id", "target", "to", "toTempId"],
            ) else {
                continue;
            };

            if source == target
                || !all_node_ids.contains(&source)
                || !all_node_ids.contains(&target)
            {
                // Drop self-loops and dangling edges pointing to non-existent tempIds
                continue;
            }

            let edge_type = parse_map_edge_type(
                pick_string(eobj, &["edgeType", "edge_type", "type", "relation"]).as_deref(),
            );
            let label = pick_string(eobj, &["label", "name", "text"])
                .unwrap_or_else(|| default_edge_label(edge_type).to_string());

            let dedup_key = (source.clone(), target.clone(), label.clone());
            if !seen_edges.insert(dedup_key) {
                continue;
            }

            edges.push(GeneratedBoardMapEdge {
                source_temp_id: source,
                target_temp_id: target,
                edge_type,
                label: if label.is_empty() { None } else { Some(label) },
            });
            if edges.len() >= 120 {
                break;
            }
        }
    }

    Ok(GeneratedBoardMapDraft {
        name,
        description,
        direction,
        groups,
        items,
        notes,
        edges,
    })
}
