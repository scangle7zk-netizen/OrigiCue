//! System & user prompt templates for OrigiCue multimodal reverse prompting and iterative refinement.
//! Ported and enhanced from `D:\anti\origicue` (read-only web reference).

use crate::models::{MediaKind, ReverseResult, StyleBias};
use crate::prompts::schema::reverse_output_schema_example_json;

/// Descriptive profile for each supported `StyleBias`.
#[derive(Debug, Clone, Copy)]
pub struct StyleBiasProfile {
    pub code: &'static str,
    pub label_zh: &'static str,
    pub prompt_hint_en: &'static str,
    pub focus_zh: &'static str,
}

/// Returns the canonical profile for a `StyleBias`.
pub fn style_bias_profile(style_bias: StyleBias) -> StyleBiasProfile {
    match style_bias {
        StyleBias::Photorealistic => StyleBiasProfile {
            code: "PHOTOREALISTIC",
            label_zh: "写实摄影",
            prompt_hint_en: "Emphasize realistic photography descriptors: camera body/lens, focal length, aperture/depth of field, natural or practical lighting, authentic skin/surface micro-textures, film stock grain, and natural color grading.",
            focus_zh: "突出镜头焦段、景深、自然布光、真实材质肌理与胶片色彩过渡",
        },
        StyleBias::Anime => StyleBiasProfile {
            code: "ANIME",
            label_zh: "动漫插画",
            prompt_hint_en: "Emphasize anime/illustration descriptors: art movement or studio sensibility, lineart precision, cel-shading or painterly rendering, character expression, stylized rim lighting, and luminous palette harmony.",
            focus_zh: "突出画风流派、线条质感、赛璐璐/厚涂光影与清透色彩氛围",
        },
        StyleBias::Render3d => StyleBiasProfile {
            code: "RENDER_3D",
            label_zh: "3D 渲染",
            prompt_hint_en: "Emphasize 3D CGI/render descriptors: Octane/Unreal Engine 5/Blender Cycles rendering quality, PBR materials, roughness/metalness, subsurface scattering, ray-traced caustics, global illumination, studio rim lighting, and clean sculptural geometry.",
            focus_zh: "突出 PBR 物理材质、光线追踪、体积光、次表面散射与工业造型精度",
        },
        StyleBias::Cinematic => StyleBiasProfile {
            code: "CINEMATIC",
            label_zh: "影视运镜",
            prompt_hint_en: "Emphasize cinematic film descriptors: shot size, camera movement (dolly, tracking, pan, crane, Steadicam, handheld), anamorphic bokeh, atmospheric haze, blocking, temporal pacing, and theatrical color grading.",
            focus_zh: "突出镜位调度、推拉摇移运镜、叙事氛围、体积光影与电影级调色",
        },
    }
}

/// Builds the canonical OrigiCue multimodal reverse system instruction.
pub fn build_system_instruction(media_kind: MediaKind, style_bias: StyleBias) -> String {
    let profile = style_bias_profile(style_bias);
    let media_clause = match media_kind {
        MediaKind::Image => "image",
        MediaKind::Video => "video, timestamped contact sheet, or chronological video keyframes",
    };

    let video_extra = if media_kind == MediaKind::Video {
        "\n- For video inputs: explicitly capture temporal progression, subject motion trajectory, camera movement (dolly/pan/tilt/tracking/orbit/static), pacing, lighting shifts, and frame-to-frame continuity."
    } else {
        ""
    };

    format!(
        "You are OrigiCue (溯词), an elite multimodal reverse-prompting director specializing in AI image and video generation (Midjourney v6.1/Niji, Flux, Stable Diffusion, Sora, Veo, Runway).\n\
         Analyze the provided {media_clause} with forensic visual precision.\n\
         Target Style Bias: {label} ({code}). {hint}\n\
         Output requirements:\n\
         1. Return ONLY a strict JSON object conforming to the required JSON schema (no markdown code fences, no preamble, no trailing commentary).\n\
         2. `promptEn` must be a rich, production-ready English generation prompt (70-160 words) capturing subject, action, composition, lighting, color palette, lens/camera motion, surface material/texture, and atmosphere.\n\
         3. `promptZh` must be a fluent, idiomatic Simplified Chinese equivalent of `promptEn`.\n\
         4. `negativePrompt` must be a concise comma-separated English negative prompt targeting realistic failure modes and artifacts.\n\
         5. `title` and every field inside `structuredTags` (`subject`, `style`, `composition`, `lighting`, `color`, `cameraMotion`, `quality`, `material`, `mood`, `environment`) must be written in clear, concise Simplified Chinese.\n\
         6. `targetPresets` must provide tailored, immediately usable English prompts for `midjourney`, `stableDiffusion`, `sora`, and `veo`.\n\
         7. Never hallucinate watermarks, UI chrome, or brand logos; focus on reproducible visual craft and creative direction.{video_extra}",
        media_clause = media_clause,
        label = profile.label_zh,
        code = profile.code,
        hint = profile.prompt_hint_en,
        video_extra = video_extra,
    )
}

/// Builds the system instruction with an explicit JSON example appended (for providers without native JSON Schema enforcement).
pub fn build_system_instruction_with_schema(
    media_kind: MediaKind,
    style_bias: StyleBias,
) -> String {
    format!(
        "{}\n\nRequired JSON Output Structure (return ONLY valid JSON matching these keys):\n{}",
        build_system_instruction(media_kind, style_bias),
        reverse_output_schema_example_json()
    )
}

/// Builds the user instruction message including dimensions, duration, keyframe/contact-sheet context, and user hints.
pub fn build_user_prompt(
    media_kind: MediaKind,
    style_bias: StyleBias,
    notes: Option<&str>,
    width: Option<u32>,
    height: Option<u32>,
    duration_sec: Option<f64>,
    keyframe_count: usize,
) -> String {
    build_user_prompt_detailed(
        media_kind,
        style_bias,
        notes,
        width,
        height,
        duration_sec,
        keyframe_count,
        false,
    )
}

/// Extended user prompt builder that explicitly describes contact sheet + keyframe layouts when used.
#[allow(clippy::too_many_arguments)]
pub fn build_user_prompt_detailed(
    media_kind: MediaKind,
    style_bias: StyleBias,
    notes: Option<&str>,
    width: Option<u32>,
    height: Option<u32>,
    duration_sec: Option<f64>,
    keyframe_count: usize,
    contact_sheet_used: bool,
) -> String {
    let profile = style_bias_profile(style_bias);
    let mut lines = vec![
        format!(
            "媒体类型：{}",
            match media_kind {
                MediaKind::Image => "图片",
                MediaKind::Video => "视频",
            }
        ),
        format!("风格偏向：{} ({})", profile.label_zh, profile.code),
        format!("重点维度：{}", profile.focus_zh),
    ];

    if let (Some(w), Some(h)) = (width, height) {
        if w > 0 && h > 0 {
            lines.push(format!("原始分辨率：{} × {}", w, h));
        }
    }

    if media_kind == MediaKind::Video {
        if let Some(dur) = duration_sec {
            if dur > 0.0 {
                lines.push(format!("视频时长：约 {:.1} 秒", dur));
            }
        }
        if contact_sheet_used && keyframe_count > 0 {
            lines.push(format!(
                "画面输入说明：已提供 1 张带时间戳网格拼图（Contact Sheet）以及按时间顺序抽取的 {} 张关键帧。请综合跨帧变化推断主体运动轨迹、镜头运镜（推/拉/摇/移/跟拍/环绕/定机位）、剪辑节奏与光影演变。",
                keyframe_count
            ));
        } else if contact_sheet_used {
            lines.push(
                "画面输入说明：已提供按时间从左到右、从上到下排列的带时间戳视频关键帧拼图（Contact Sheet）。请结合网格时序推断主体动作、镜头运镜、节奏与光影变化。"
                    .to_string(),
            );
        } else if keyframe_count > 0 {
            lines.push(format!(
                "画面输入说明：以下附带按时间顺序均匀抽取的 {} 张视频关键帧，请综合跨帧变化推断主体运动轨迹、运镜方式与光影节奏。",
                keyframe_count
            ));
        } else {
            lines.push(
                "画面输入说明：已提供原生视频文件，请完整观察时间轴上的动作、镜头调度、景别切换、光影与氛围节奏。"
                    .to_string(),
            );
        }
    }

    if let Some(extra) = notes.map(str::trim).filter(|s| !s.is_empty()) {
        lines.push(format!("用户补充说明 / 目标倾向：{}", extra));
    }

    lines.push("请严格按照 JSON Schema 输出完整结构化反推结果，不要输出多余解释。".to_string());
    lines.join("\n")
}

/// Builds the system instruction for iterative prompt refinement mode.
pub fn build_refine_system_instruction(
    media_kind: MediaKind,
    style_bias: StyleBias,
    include_schema_example: bool,
) -> String {
    let profile = style_bias_profile(style_bias);
    let base = format!(
        "You are OrigiCue (溯词), an elite AI prompt refinement director.\n\
         Your task is to iteratively refine an existing structured reverse-prompting JSON result according to the user's new creative direction, while preserving all faithful visual anchors from the original analysis that were not asked to change.\n\
         Modality: {modality} | Target Style Bias: {label} ({code}). {hint}\n\
         Refinement rules:\n\
         1. Return ONLY a complete, updated JSON object matching the exact OrigiCue schema (no markdown fences, no commentary).\n\
         2. Clearly apply the user's refinement request across `promptEn`, `promptZh`, `negativePrompt` (if relevant), `structuredTags`, `targetPresets` (`midjourney`, `stableDiffusion`, `sora`, `veo`), and `tags`.\n\
         3. Keep `title` and `structuredTags` in clear Simplified Chinese, `promptEn` and `targetPresets` in idiomatic production-ready English.\n\
         4. Maintain coherence: do not drop important subject/scene details unless the user explicitly asks to replace or remove them.",
        modality = match media_kind {
            MediaKind::Image => "IMAGE",
            MediaKind::Video => "VIDEO",
        },
        label = profile.label_zh,
        code = profile.code,
        hint = profile.prompt_hint_en,
    );

    if include_schema_example {
        format!(
            "{base}\n\nRequired JSON Output Structure:\n{}",
            reverse_output_schema_example_json()
        )
    } else {
        base
    }
}

/// Builds the user prompt for iterative prompt refinement given a previous `ReverseResult`
/// and the user's incremental instruction (e.g., "更强调胶片颗粒与暖色逆光").
pub fn build_refine_user_prompt(previous: &ReverseResult, instruction: &str) -> String {
    let previous_snapshot = serde_json::json!({
        "title": previous.title,
        "targetModel": previous.target_model,
        "promptEn": previous.prompt_en,
        "promptZh": previous.prompt_zh,
        "negativePrompt": previous.negative_prompt,
        "tags": previous.tags,
        "structuredTags": previous.structured_tags,
        "targetPresets": previous.target_presets,
    });

    let serialized = serde_json::to_string_pretty(&previous_snapshot)
        .unwrap_or_else(|_| previous.prompt_en.clone());

    format!(
        "以下是当前版本的反推结果 JSON：\n{}\n\n用户精修要求：\n{}\n\n请基于以上内容产出精修迭代后的完整 JSON（保留所有必填字段，直接输出纯 JSON）。",
        serialized,
        instruction.trim()
    )
}
