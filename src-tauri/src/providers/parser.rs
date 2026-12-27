//! Resilient structured JSON parser for LLM reverse-prompting outputs.
//!
//! Capabilities:
//! - Strips Markdown code fences (` ```json ` / ` ``` `) even when surrounded by commentary.
//! - Extracts the first balanced top-level JSON object `{ ... }` without being fooled by braces inside strings.
//! - Repairs trailing commas before `}` or `]` outside quoted strings (never mutating commas inside strings).
//! - Tolerates camelCase / snake_case / common alias differences and missing optional fields.
//! - On failure, returns a clear Chinese `AppError` (`ProviderResponseInvalid`) with `raw_output` preserved.

use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::models::{
    KnowledgeItemKind, OrganizeResult, ReverseStructuredTags, ReverseTargetPresets,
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
