//! System prompts, JSON schema, and clipboard bridge prompt builder for manual AI knowledge organization.

use serde_json::{json, Value};

use crate::models::{KnowledgeItem, KnowledgeItemKind};

const MAX_EXISTING_TAGS_IN_PROMPT: usize = 60;
const MAX_CONTENT_CHARS_IN_PROMPT: usize = 6000;

/// Returns the strict JSON Schema for `OrganizeResult` (compatible with Gemini Interactions API
/// `response_format.schema`). Constrains `categoryName` to `existing_categories` via `enum` when non-empty.
pub fn organize_output_json_schema(existing_categories: &[String]) -> Value {
    let category_prop = if existing_categories.is_empty() {
        json!({
            "type": "string",
            "description": "Best matching existing category name in Simplified Chinese."
        })
    } else {
        json!({
            "type": "string",
            "enum": existing_categories,
            "description": "MUST be selected verbatim from the provided existing category list. Never invent a new category."
        })
    };

    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["title", "summary", "categoryName", "tags", "suggestedKind"],
        "properties": {
            "title": {
                "type": "string",
                "description": "Concise Simplified Chinese title (6-24 characters) accurately capturing the note, link, prompt, or visual asset."
            },
            "summary": {
                "type": "string",
                "description": "Concise 1-2 sentence Simplified Chinese summary (30-120 characters) distilling key value and actionable takeaways."
            },
            "categoryName": category_prop,
            "tags": {
                "type": "array",
                "items": { "type": "string" },
                "description": "3 to 6 concise Chinese or bilingual tags; prioritize reusing existing tags when relevant."
            },
            "suggestedKind": {
                "type": "string",
                "enum": ["note", "link", "image", "video", "prompt", "mixed"],
                "description": "Most accurate knowledge item kind."
            }
        }
    })
}

/// Human-readable JSON example for providers without native JSON Schema enforcement and Clipboard Bridge.
pub fn organize_output_schema_example_json() -> &'static str {
    r#"{
  "title": "6-24字简体中文精准标题",
  "summary": "1-2句简明中文摘要（30-120字），提炼核心观点或用途",
  "categoryName": "必须从下方提供的现有分类列表中原样选择一个分类名称",
  "tags": ["标签1", "标签2", "标签3", "标签4"],
  "suggestedKind": "note"
}"#
}

/// Builds the system instruction for manually-triggered AI knowledge organization.
pub fn build_organize_system_instruction(
    existing_categories: &[String],
    existing_tags: &[String],
    include_schema_example: bool,
) -> String {
    let categories_text = if existing_categories.is_empty() {
        "随想待办".to_string()
    } else {
        existing_categories.join("、")
    };

    let tags_clause = if existing_tags.is_empty() {
        "当前尚无历史标签，请提炼 3-6 个简洁精准的中文或中英双语标签。".to_string()
    } else {
        let preview: Vec<&str> = existing_tags
            .iter()
            .take(MAX_EXISTING_TAGS_IN_PROMPT)
            .map(String::as_str)
            .collect();
        format!(
            "已有标签库（请优先复用语义匹配的已有标签，不足再补充新标签，总数控制在 3-6 个）：{}",
            preview.join("、")
        )
    };

    let base = format!(
        "You are OrigiCue (溯词), a calm, structured personal knowledge organizer.\n\
         Analyze the provided user note, saved link metadata, prompt, or attached images, and organize it into clean structured metadata.\n\
         Strict rules:\n\
         1. Return ONLY a strict JSON object (no markdown fences, no commentary).\n\
         2. `title`: concise Simplified Chinese title (6-24 chars). Do not fabricate facts.\n\
         3. `summary`: 1-2 crisp Simplified Chinese sentences (30-120 chars) capturing core insight or reusable value.\n\
         4. `categoryName`: MUST be chosen verbatim from this exact existing category list: [{categories}]. NEVER invent or modify category names.\n\
         5. `tags`: 3 to 6 concise tags. {tags_clause}\n\
         6. `suggestedKind`: one of `note`, `link`, `image`, `video`, `prompt`, `mixed`.\n\
         7. Never hallucinate content that is not present in the user's original material.",
        categories = categories_text,
        tags_clause = tags_clause,
    );

    if include_schema_example {
        format!(
            "{base}\n\nRequired JSON Output Structure:\n{}",
            organize_output_schema_example_json()
        )
    } else {
        base
    }
}

/// Builds the user prompt containing the item's raw text, link metadata, media summary,
/// existing categories/tags, and optional user instruction.
pub fn build_organize_user_prompt(
    item: &KnowledgeItem,
    existing_categories: &[String],
    existing_tags: &[String],
    instruction: Option<&str>,
    attached_image_count: usize,
) -> String {
    let mut lines: Vec<String> = vec![
        format!("当前条目类型：{}", knowledge_kind_label(item.kind)),
    ];

    if !item.title.trim().is_empty() {
        lines.push(format!("用户已填标题：{}", item.title.trim()));
    }

    if let Some(url) = item
        .source_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lines.push(format!("来源链接：{}", url));
    }

    if let Some(meta) = &item.link_metadata {
        let mut meta_parts = Vec::new();
        if let Some(site) = meta.site_name.as_deref().filter(|s| !s.trim().is_empty()) {
            meta_parts.push(format!("站点：{}", site.trim()));
        }
        if let Some(t) = meta.title.as_deref().filter(|s| !s.trim().is_empty()) {
            meta_parts.push(format!("网页标题：{}", t.trim()));
        }
        if let Some(d) = meta.description.as_deref().filter(|s| !s.trim().is_empty()) {
            meta_parts.push(format!("网页描述：{}", d.trim()));
        }
        if !meta_parts.is_empty() {
            lines.push(format!("链接元信息：{}", meta_parts.join(" | ")));
        }
    }

    if !item.content.trim().is_empty() {
        let content_excerpt = truncate_chars(item.content.trim(), MAX_CONTENT_CHARS_IN_PROMPT);
        lines.push(format!("用户原文内容：\n{}", content_excerpt));
    }

    if attached_image_count > 0 {
        lines.push(format!(
            "附带图片：共附带 {} 张本地图片，请结合图片视觉内容一起整理标题、摘要与标签。",
            attached_image_count
        ));
    } else if !item.media.is_empty() {
        lines.push(format!(
            "关联媒体：条目包含 {} 个本地媒体附件。",
            item.media.len()
        ));
    }

    if !existing_categories.is_empty() {
        lines.push(format!(
            "可选分类（必须从中原样选一个）：{}",
            existing_categories.join("、")
        ));
    }

    if !existing_tags.is_empty() {
        let preview: Vec<&str> = existing_tags
            .iter()
            .take(MAX_EXISTING_TAGS_IN_PROMPT)
            .map(String::as_str)
            .collect();
        lines.push(format!("已有标签参考（优先复用）：{}", preview.join("、")));
    }

    if let Some(extra) = instruction.map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(format!("用户补充整理偏好：{}", extra));
    }

    lines.push("请严格输出符合 JSON Schema 的整理结果，不要输出额外解释。".to_string());
    lines.join("\n\n")
}

/// Builds a copy-ready clipboard bridge prompt package for manual AI organization in any external AI client.
pub fn build_clipboard_organize_prompt(
    item: &KnowledgeItem,
    existing_categories: &[String],
    existing_tags: &[String],
    instruction: Option<&str>,
) -> String {
    let categories_text = if existing_categories.is_empty() {
        "随想待办".to_string()
    } else {
        existing_categories.join("、")
    };

    let body = build_organize_user_prompt(item, existing_categories, existing_tags, instruction, 0);

    format!(
        "你是 OrigiCue（溯词）个人知识库整理助手。请根据下方素材输出结构化整理 JSON。\n\n\
         【整理规则】\n\
         1. 只输出一个合法 JSON 对象（可用 ```json 代码块包裹，不要附带其他说明文字）。\n\
         2. `categoryName` 必须从以下现有分类中原样选择，绝不自造新分类：{categories}\n\
         3. `tags` 输出 3-6 个精炼标签，优先复用已有标签。\n\
         4. `suggestedKind` 仅限：note / link / image / video / prompt / mixed。\n\n\
         【待整理素材】\n\
         {body}\n\n\
         【严格输出 JSON 格式】\n\
         ```json\n\
         {schema}\n\
         ```",
        categories = categories_text,
        body = body,
        schema = organize_output_schema_example_json(),
    )
}

/// Concise Chinese guidance for the Clipboard Bridge organize panel.
pub fn build_clipboard_organize_instructions(has_images: bool) -> String {
    if has_images {
        "1. 整理指令已就绪，请打开您常用的任意 AI 客户端粘贴指令。\n\
         2. 如条目含图片，可一并上传图片以获得更准确的视觉摘要与标签。\n\
         3. 复制 AI 返回的 JSON 回复，回到 OrigiCue 点击「解析并应用」即可（支持一键撤销）。"
            .to_string()
    } else {
        "1. 整理指令已就绪，请打开您常用的任意 AI 客户端粘贴并发送。\n\
         2. 复制 AI 返回的完整 JSON 回复。\n\
         3. 回到 OrigiCue 粘贴并点击「解析并应用」即可自动归类并保留撤销快照。"
            .to_string()
    }
}

fn knowledge_kind_label(kind: KnowledgeItemKind) -> &'static str {
    match kind {
        KnowledgeItemKind::Note => "note（速记/灵感）",
        KnowledgeItemKind::Link => "link（网页链接）",
        KnowledgeItemKind::Image => "image（图片素材）",
        KnowledgeItemKind::Video => "video（视频素材）",
        KnowledgeItemKind::Prompt => "prompt（AI 提示词）",
        KnowledgeItemKind::Mixed => "mixed（混合条目）",
    }
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let head: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}
