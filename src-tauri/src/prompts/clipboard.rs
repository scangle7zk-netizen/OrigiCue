//! Clipboard Bridge prompt package builder.
//! Packages system instructions, style bias guidance, user notes, and the strict JSON schema
//! into clean, copy-ready text that users can paste into any AI client they already subscribe to.

use crate::models::{MediaKind, StyleBias};
use crate::prompts::schema::reverse_output_schema_example_json;
use crate::prompts::templates::style_bias_profile;

/// Builds a self-contained clipboard prompt package ready to paste into ChatGPT, Claude, Gemini,
/// Kimi, Qwen, or any other multimodal AI client.
pub fn build_clipboard_bridge_prompt(
    media_kind: MediaKind,
    style_bias: StyleBias,
    notes: Option<&str>,
    has_contact_sheet: bool,
    keyframe_count: usize,
) -> String {
    let profile = style_bias_profile(style_bias);
    let media_desc = match media_kind {
        MediaKind::Image => "我上传的图片",
        MediaKind::Video if has_contact_sheet => {
            "我上传的视频关键帧拼图（Contact Sheet，按时间从左到右、从上到下排列）"
        }
        MediaKind::Video if keyframe_count > 0 => "我上传的一组按时间顺序排列的视频关键帧",
        MediaKind::Video => "我上传的视频素材",
    };

    let mut sections = vec![
        format!(
            "你是 OrigiCue（溯词）专业 AI 提示词反推导演。请仔细分析{}，严格按照以下风格偏向与 JSON 格式输出反推结果。",
            media_desc
        ),
        format!(
            "【风格偏向】{}（{}）\n【分析重点】{}",
            profile.label_zh, profile.code, profile.focus_zh
        ),
    ];

    if media_kind == MediaKind::Video {
        sections.push(
            "【视频专项要求】请重点拆解时间轴上的主体动作变化、镜头运镜（推/拉/摇/移/跟拍/环绕/定机位）、景别过渡、光影节奏与帧间一致性，并在 `targetPresets.sora` 与 `targetPresets.veo` 中给出可直接使用的英文视频提示词。"
                .to_string(),
        );
    }

    if let Some(extra) = notes.map(str::trim).filter(|s| !s.is_empty()) {
        sections.push(format!("【用户补充要求】{}", extra));
    }

    sections.push(format!(
        "【严格输出要求】\n\
         1. 请只输出一个合法的 JSON 对象（可用 ```json 代码块包裹，但不要夹杂额外解释段落）。\n\
         2. `promptEn` 与 `targetPresets` 使用高质量、可直接用于生成的英文；`title`、`promptZh`、`structuredTags` 使用清晰自然的简体中文。\n\
         3. `structuredTags` 请尽量填全主体、风格、构图、光线、色彩、镜头运镜、画质、材质、氛围与环境等维度。\n\
         4. 必须严格使用以下字段名：\n\n```json\n{}\n```",
        reverse_output_schema_example_json()
    ));

    sections.join("\n\n")
}

/// Builds concise Chinese step-by-step usage guidance for the UI clipboard bridge panel.
pub fn build_clipboard_bridge_instructions(
    media_kind: MediaKind,
    has_contact_sheet: bool,
) -> String {
    let media_step = match media_kind {
        MediaKind::Image => "上传原图",
        MediaKind::Video if has_contact_sheet => "上传自动生成的视频关键帧拼图（或原视频）",
        MediaKind::Video => "上传视频文件或关键帧拼图",
    };
    format!(
        "1. 反推指令已准备就绪，请打开您已订阅的任意 AI 客户端（网页或桌面端）。\n\
         2. 在对话框中粘贴指令并{}（可点击按钮快速定位本地媒体文件）。\n\
         3. 复制 AI 返回的完整 JSON 回复，回到 OrigiCue 粘贴并点击「解析导入」即可生成结构化结果。",
        media_step
    )
}
