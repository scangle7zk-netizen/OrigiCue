//! Strict JSON Schema and human-readable JSON template for OrigiCue reverse outputs.
//! Compatible with Gemini Interactions API `response_format.schema` and OpenAI-Compatible structured prompts.

use serde_json::{json, Value};

/// Returns the canonical JSON Schema subset supported by Gemini Interactions API
/// (`response_format: { type: "text", mime_type: "application/json", schema }`)
/// and OpenAI Structured Outputs.
pub fn reverse_output_json_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "title",
            "targetModel",
            "promptEn",
            "promptZh",
            "negativePrompt",
            "tags",
            "structuredTags",
            "targetPresets"
        ],
        "properties": {
            "title": {
                "type": "string",
                "description": "Concise Simplified Chinese title summarizing the scene/subject (8-24 Chinese characters)."
            },
            "targetModel": {
                "type": "string",
                "description": "Recommended target generation model, e.g. 'Midjourney v6.1 / Flux.1' or 'Sora / Veo'."
            },
            "promptEn": {
                "type": "string",
                "description": "Detailed, production-ready English prompt faithfully recreating visual, material, lighting, and motion characteristics."
            },
            "promptZh": {
                "type": "string",
                "description": "Idiomatic, faithful Simplified Chinese version of promptEn."
            },
            "negativePrompt": {
                "type": "string",
                "description": "Concise English negative prompt listing artifacts and undesired traits to avoid."
            },
            "tags": {
                "type": "array",
                "items": { "type": "string" },
                "description": "5 to 8 concise Chinese or bilingual tags describing style, lighting, subject, material, and camera."
            },
            "structuredTags": {
                "type": "object",
                "additionalProperties": false,
                "required": [
                    "subject",
                    "style",
                    "composition",
                    "lighting",
                    "color",
                    "cameraMotion",
                    "quality",
                    "material",
                    "mood",
                    "environment"
                ],
                "properties": {
                    "subject": {
                        "type": "string",
                        "description": "Simplified Chinese description of the main subject, pose, and action."
                    },
                    "style": {
                        "type": "string",
                        "description": "Simplified Chinese description of art, photography, or render style."
                    },
                    "composition": {
                        "type": "string",
                        "description": "Simplified Chinese description of framing, perspective, focal point, and shot size."
                    },
                    "lighting": {
                        "type": "string",
                        "description": "Simplified Chinese description of light sources, direction, shadow quality, and contrast."
                    },
                    "color": {
                        "type": "string",
                        "description": "Simplified Chinese description of color palette, saturation, and grading."
                    },
                    "cameraMotion": {
                        "type": "string",
                        "description": "Simplified Chinese description of lens focal length, depth of field, and camera movement."
                    },
                    "quality": {
                        "type": "string",
                        "description": "Simplified Chinese description of sharpness, detail density, and film/render quality."
                    },
                    "material": {
                        "type": "string",
                        "description": "Simplified Chinese description of surface materials, fabric, metal, glass, skin, or tactile textures."
                    },
                    "mood": {
                        "type": "string",
                        "description": "Simplified Chinese description of atmosphere and emotional tone."
                    },
                    "environment": {
                        "type": "string",
                        "description": "Simplified Chinese description of setting, background, and weather."
                    }
                }
            },
            "targetPresets": {
                "type": "object",
                "additionalProperties": false,
                "required": ["midjourney", "stableDiffusion", "sora", "veo"],
                "properties": {
                    "midjourney": {
                        "type": "string",
                        "description": "Midjourney v6.1 / Niji formatted English prompt with parameters like --ar and --style."
                    },
                    "stableDiffusion": {
                        "type": "string",
                        "description": "Stable Diffusion / Flux tag-rich weighted English prompt."
                    },
                    "sora": {
                        "type": "string",
                        "description": "Sora video generation English prompt describing temporal progression and motion."
                    },
                    "veo": {
                        "type": "string",
                        "description": "Veo / Runway cinematic video generation English prompt."
                    }
                }
            }
        }
    })
}

/// Human-readable JSON output contract embedded in non-schema-enforced prompts
/// (Anthropic Messages, generic OpenAI-compatible models, and Clipboard Bridge).
pub fn reverse_output_schema_example_json() -> &'static str {
    r#"{
  "title": "8-24字简体中文画面标题",
  "targetModel": "Midjourney v6.1 / Flux.1 或 Sora / Veo",
  "promptEn": "Detailed production-ready English prompt (70-160 words)...",
  "promptZh": "自然流畅的简体中文完整提示词...",
  "negativePrompt": "watermark, text overlay, blurry, lowres, deformed anatomy...",
  "tags": ["风格标签", "光影标签", "材质标签", "镜头标签", "氛围标签"],
  "structuredTags": {
    "subject": "主体与动作（简体中文）",
    "style": "艺术/摄影/渲染风格（简体中文）",
    "composition": "构图、景别与视角（简体中文）",
    "lighting": "光源、方向与明暗层次（简体中文）",
    "color": "主色调、配色与调色风格（简体中文）",
    "cameraMotion": "镜头焦段、景深与运镜方式（简体中文）",
    "quality": "画质、清晰度与胶片/渲染质感（简体中文）",
    "material": "表面材质、纹理与触感细节（简体中文）",
    "mood": "情绪氛围与叙事质感（简体中文）",
    "environment": "环境背景、时间与天气（简体中文）"
  },
  "targetPresets": {
    "midjourney": "English prompt tailored for Midjourney v6.1 / Niji --ar 16:9 --style raw --v 6.1",
    "stableDiffusion": "masterpiece, best quality, tag-rich prompt for Stable Diffusion / Flux...",
    "sora": "Temporal motion-rich English prompt tailored for Sora...",
    "veo": "Cinematic 24fps English prompt tailored for Veo / Runway..."
  }
}"#
}
