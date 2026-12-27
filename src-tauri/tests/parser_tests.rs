//! Integration tests for OrigiCue's resilient LLM structured JSON parser (`providers::parser`).

use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::providers::parser::{
    extract_all_json_objects, extract_fenced_blocks, extract_first_json_object,
    parse_reverse_output, parse_reverse_output_detailed, repair_trailing_commas,
};

#[test]
fn parses_clean_camel_case_json_completely() {
    let raw = r#"{
        "title": "霓虹雨夜街拍写实摄影",
        "targetModel": "Midjourney v6.1 / Flux.1",
        "promptEn": "Cinematic candid street portrait in Tokyo rain, wet neon reflections, 50mm f/1.4",
        "promptZh": "东京雨夜霓虹街拍写实人像，潮湿反光与 50mm f/1.4 浅景深",
        "negativePrompt": "cartoon, blurry, watermark, lowres",
        "structuredTags": {
            "subject": "撑透明雨伞的行人侧影",
            "style": "纪实写实胶片摄影",
            "composition": "三分法中景纵深构图",
            "lighting": "霓虹招牌侧逆光",
            "color": "青蓝暗部与品红暖高光",
            "cameraMotion": "静态 50mm 定焦浅景深",
            "quality": "细腻银盐胶片颗粒，高解析度",
            "material": "湿润沥青路面、透明雨伞水珠、羊毛大衣",
            "mood": "静谧微凉的都市夜晚氛围",
            "environment": "繁华而微雨的东京商业街巷"
        },
        "targetPresets": {
            "midjourney": "Tokyo rain street portrait --ar 3:4 --style raw --v 6.1",
            "stableDiffusion": "masterpiece, photorealistic, Tokyo rain neon reflections",
            "sora": "Slow handheld tracking shot through rain-soaked Tokyo alley at night",
            "veo": "Live-action 24fps night rain street shot with glowing neon bokeh"
        },
        "tags": ["写实摄影", "雨夜", "霓虹", "50mm"]
    }"#;

    let parsed = parse_reverse_output(raw).expect("clean JSON should parse");
    assert_eq!(parsed.title, "霓虹雨夜街拍写实摄影");
    assert_eq!(parsed.target_model, "Midjourney v6.1 / Flux.1");
    assert!(parsed.prompt_en.contains("Tokyo rain"));
    assert!(parsed.prompt_zh.contains("东京雨夜"));
    assert_eq!(parsed.negative_prompt, "cartoon, blurry, watermark, lowres");
    assert_eq!(
        parsed.structured_tags.material.as_deref(),
        Some("湿润沥青路面、透明雨伞水珠、羊毛大衣")
    );
    assert_eq!(
        parsed.structured_tags.camera_motion.as_deref(),
        Some("静态 50mm 定焦浅景深")
    );
    assert!(parsed
        .target_presets
        .midjourney
        .as_deref()
        .unwrap_or("")
        .contains("--v 6.1"));
    assert!(parsed
        .target_presets
        .veo
        .as_deref()
        .unwrap_or("")
        .contains("24fps"));
    assert_eq!(parsed.tags, vec!["写实摄影", "雨夜", "霓虹", "50mm"]);
}

#[test]
fn parses_fenced_json_with_surrounding_commentary_and_stray_braces() {
    let raw = r#"好的！我已仔细分析了这张画面（注意：{这里是非JSON说明文字}），以下是符合规范的反推结果：

```json
{
  "title": "雪山日出电影感航拍",
  "promptEn": "Aerial drone view over snow-capped peaks at sunrise, golden alpenglow, wispy clouds",
  "promptZh": "日出时分雪山峰顶航拍，金色日照金山与薄雾云海",
  "negativePrompt": "overexposed, text, watermark",
  "structuredTags": {
    "subject": "连绵雪山主峰",
    "lighting": "低角度金色晨光"
  },
  "tags": ["航拍", "雪山", "日出"]
}
```

希望这份提示词对你的创作有帮助！如需调整镜头焦段请随时告诉我。"#;

    let blocks = extract_fenced_blocks(raw);
    assert_eq!(blocks.len(), 1);

    let parsed = parse_reverse_output(raw).expect("fenced JSON with commentary should parse");
    assert_eq!(parsed.title, "雪山日出电影感航拍");
    assert!(parsed.prompt_en.contains("alpenglow"));
    assert_eq!(parsed.structured_tags.subject.as_deref(), Some("连绵雪山主峰"));
    // Missing targetPresets should gracefully fall back to promptEn
    assert_eq!(
        parsed.target_presets.midjourney.as_deref(),
        Some(parsed.prompt_en.as_str())
    );
}

#[test]
fn repairs_trailing_commas_without_corrupting_commas_inside_strings() {
    let broken_json = r#"{
        "title": "字符串内含逗号, }, ], 均不能被误删",
        "promptEn": "dramatic chiaroscuro, velvet drapery, [detail, ], {style, }, ultra-detailed",
        "promptZh": "戏剧化明暗对比，天鹅绒质感，保留 }, ] 内部逗号",
        "negativePrompt": "lowres, blur,",
        "structuredTags": {
            "subject": "静物与织物, 含逗号,",
            "material": "丝绒, 铜器, 大理石",
        },
        "tags": ["静物", "古典光影", ],
    }"#;

    let repaired = repair_trailing_commas(broken_json);
    assert!(repaired.contains("字符串内含逗号, }, ], 均不能被误删"));
    assert!(repaired.contains("dramatic chiaroscuro, velvet drapery, [detail, ], {style, }, ultra-detailed"));
    assert!(repaired.contains("lowres, blur,"));

    let parsed = parse_reverse_output(broken_json).expect("trailing commas should be repaired");
    assert_eq!(parsed.title, "字符串内含逗号, }, ], 均不能被误删");
    assert_eq!(
        parsed.prompt_en,
        "dramatic chiaroscuro, velvet drapery, [detail, ], {style, }, ultra-detailed"
    );
    assert_eq!(parsed.negative_prompt, "lowres, blur,");
    assert_eq!(
        parsed.structured_tags.subject.as_deref(),
        Some("静物与织物, 含逗号,")
    );
    assert_eq!(parsed.tags, vec!["静物", "古典光影"]);
}

#[test]
fn supports_snake_case_aliases_and_comma_string_tags() {
    let raw = r#"说明文本在前 {invalid non-json block}
    {
        "scene_title": "水墨丹青国风山谷",
        "target_model": "Flux.1 Dev",
        "prompt_en": "Traditional Chinese ink wash landscape with misty jade peaks",
        "prompt_zh": "传统水墨丹青山水画，烟雨青峰与留白意境",
        "negative_prompt": "3d cgi, neon, photo",
        "structured_tags": {
            "main_subject": "远山与孤舟",
            "art_style": "写意水墨国画",
            "camera": "高远平视散点透视",
            "texture": "宣纸纤维与墨色晕染",
            "atmosphere": "空灵幽远"
        },
        "target_presets": {
            "mj": "ink wash peaks --ar 16:9",
            "sd": "chinese ink painting, masterpiece",
            "video_sora": "Drifting ink clouds gliding past misty mountain peaks",
            "video_veo": "Slow horizontal pan over serene ink-wash mountain valley"
        },
        "tags": "国风, 水墨，山水、留白, 国风"
    }"#;

    let objects = extract_all_json_objects(raw);
    assert_eq!(objects.len(), 2);
    assert!(extract_first_json_object(raw).is_some());

    let parsed = parse_reverse_output(raw).expect("snake_case and aliases should parse");
    assert_eq!(parsed.title, "水墨丹青国风山谷");
    assert_eq!(parsed.target_model, "Flux.1 Dev");
    assert_eq!(parsed.structured_tags.subject.as_deref(), Some("远山与孤舟"));
    assert_eq!(parsed.structured_tags.style.as_deref(), Some("写意水墨国画"));
    assert_eq!(
        parsed.structured_tags.camera_motion.as_deref(),
        Some("高远平视散点透视")
    );
    assert_eq!(
        parsed.structured_tags.material.as_deref(),
        Some("宣纸纤维与墨色晕染")
    );
    assert_eq!(parsed.structured_tags.mood.as_deref(), Some("空灵幽远"));
    assert_eq!(
        parsed.target_presets.midjourney.as_deref(),
        Some("ink wash peaks --ar 16:9")
    );
    assert_eq!(
        parsed.target_presets.stable_diffusion.as_deref(),
        Some("chinese ink painting, masterpiece")
    );
    assert!(parsed
        .target_presets
        .sora
        .as_deref()
        .unwrap_or("")
        .contains("Drifting ink clouds"));
    assert!(parsed
        .target_presets
        .veo
        .as_deref()
        .unwrap_or("")
        .contains("Slow horizontal pan"));
    // Deduplicates repeated tag "国风"
    assert_eq!(parsed.tags, vec!["国风", "水墨", "山水", "留白"]);
}

#[test]
fn derives_fallback_title_and_fills_missing_bilingual_counterpart() {
    let raw = r#"{
        "promptEn": "Minimalist brushed titanium headphones on travertine stone, soft studio lighting"
    }"#;

    let parsed = parse_reverse_output(raw).expect("single-language prompt should succeed");
    assert_eq!(parsed.prompt_zh, parsed.prompt_en);
    assert!(!parsed.title.is_empty());
}

#[test]
fn rejects_invalid_or_incomplete_json_and_preserves_raw_output() {
    let invalid_raw = "抱歉，我暂时无法按 JSON 返回。\n这里是原始分析草稿：\n光线柔和、主体清晰。";
    let err = parse_reverse_output(invalid_raw).expect_err("non-JSON text must fail");
    assert_eq!(err.code, ErrorCode::ProviderResponseInvalid);
    assert!(err.retryable);
    assert!(err.message.contains("无法解析"));
    assert_eq!(err.raw_output.as_deref(), Some(invalid_raw));

    // Valid JSON object but missing both promptEn and promptZh
    let missing_prompts = r#"{"title": "只有标题", "tags": ["test"]}"#;
    let err2 = parse_reverse_output(missing_prompts).expect_err("missing prompts must fail");
    assert_eq!(err2.code, ErrorCode::ProviderResponseInvalid);
    assert_eq!(err2.raw_output.as_deref(), Some(missing_prompts));

    // Empty input
    let detailed = parse_reverse_output_detailed("   ").expect_err("empty input must fail");
    assert!(detailed.reason.contains("为空"));
}

#[test]
fn redacts_api_keys_inside_preserved_raw_output_on_parse_failure() {
    let leaked_raw = "Error response echoing key sk-ant-test1234567890abcdef and AIzaSyFakeGoogleKey9876543210";
    let err = parse_reverse_output(leaked_raw).expect_err("invalid JSON should fail");
    let preserved = err.raw_output.as_deref().unwrap_or("");
    assert!(!preserved.contains("sk-ant-test1234567890abcdef"));
    assert!(!preserved.contains("AIzaSyFakeGoogleKey9876543210"));
    assert!(preserved.contains("[REDACTED_KEY]"));
}
