//! Integration tests for all 6 OrigiCue Provider adapters using local `wiremock` servers
//! and `tempfile::tempdir()`. Zero real external network or paid API calls.

use std::path::Path;
use std::time::Duration;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};
use wiremock::matchers::{header, header_exists, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    AppSettings, ClipboardBridgeParsePayload, ClipboardBridgePreparePayload, MediaKind,
    ProviderCapabilities, ProviderConfig, ProviderKind, ReverseResult, StyleBias,
    DEFAULT_GEMINI_MODEL, PROVIDER_ID_ANTHROPIC, PROVIDER_ID_CLI, PROVIDER_ID_CLIPBOARD,
    PROVIDER_ID_GEMINI, PROVIDER_ID_MOCK, PROVIDER_ID_OPENAI,
};
use origicue_desktop_lib::providers::anthropic::{AnthropicProvider, ANTHROPIC_API_VERSION};
use origicue_desktop_lib::providers::cli_bridge::{
    ensure_cli_bridge_enabled, render_cli_args, validate_cli_command, CliBridgeProvider,
};
use origicue_desktop_lib::providers::clipboard_bridge::{
    parse_clipboard_response, prepare_clipboard_package, ClipboardBridgeProvider,
};
use origicue_desktop_lib::providers::gemini::{
    is_deprecated_gemini_model, sanitize_gemini_model, validate_gemini_upload_url, GeminiProvider,
    GEMINI_API_REVISION,
};
use origicue_desktop_lib::providers::mock::MockProvider;
use origicue_desktop_lib::providers::openai_compatible::OpenAiCompatibleProvider;
use origicue_desktop_lib::providers::traits::{
    ProviderCallContext, ProviderMediaAsset, ProviderReverseInput, RefineContext, ReverseProvider,
};
use origicue_desktop_lib::state::{AppState, CancelToken};
use origicue_desktop_lib::storage;

const SAMPLE_REVERSE_JSON: &str = r#"{
  "title": "黄昏海滨赛博建筑摄影",
  "targetModel": "Midjourney v6.1 / Flux.1",
  "promptEn": "Cinematic architectural photograph of a coastal glass pavilion at dusk, warm amber horizon reflecting across wet basalt tiles, 35mm anamorphic lens",
  "promptZh": "黄昏海滨玻璃展馆建筑摄影，暖琥珀色地平线倒映在湿润玄武岩地面，35mm 变形宽银幕镜头",
  "negativePrompt": "cartoon, blurry, lowres, watermark, text",
  "structuredTags": {
    "subject": "海滨现代玻璃建筑展馆",
    "style": "建筑纪实与电影静帧风格",
    "composition": "广角对称引导线构图",
    "lighting": "黄昏低角度侧逆暖光",
    "color": "暖琥珀与深海青灰对比",
    "cameraMotion": "35mm 静态广角镜头",
    "quality": "8K 高解析度与细腻胶片颗粒",
    "material": "通透低铁玻璃、拉丝铝与湿润玄武岩",
    "mood": "宁静而宏大的海滨暮色",
    "environment": "雨后海滨广场与远方海面"
  },
  "targetPresets": {
    "midjourney": "Coastal glass pavilion at dusk --ar 16:9 --style raw --v 6.1",
    "stableDiffusion": "masterpiece, architectural photo, coastal glass pavilion, dusk light",
    "sora": "Slow dolly-in across a wet coastal plaza toward a glowing glass pavilion at dusk",
    "veo": "Cinematic 24fps twilight architectural shot with shimmering reflections"
  },
  "tags": ["建筑摄影", "海滨", "黄昏", "35mm"]
}"#;

fn create_temp_png(dir: &Path, filename: &str) -> std::path::PathBuf {
    let file_path = dir.join(filename);
    let img = RgbaImage::from_pixel(32, 24, Rgba([40, 120, 210, 255]));
    DynamicImage::ImageRgba8(img)
        .save_with_format(&file_path, ImageFormat::Png)
        .expect("write temp png");
    file_path
}

fn create_temp_fake_video(dir: &Path, filename: &str, size_bytes: usize) -> std::path::PathBuf {
    let file_path = dir.join(filename);
    let mut bytes = vec![0u8; size_bytes.max(32)];
    bytes[..16].copy_from_slice(b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00");
    std::fs::write(&file_path, &bytes).expect("write temp video");
    file_path
}

fn make_provider_config(
    id: &str,
    kind: ProviderKind,
    base_url: Option<String>,
    default_model: &str,
) -> ProviderConfig {
    ProviderConfig {
        id: id.to_string(),
        name: format!("Test {id}"),
        kind,
        builtin: id.starts_with("builtin-"),
        enabled: true,
        base_url,
        default_model: default_model.to_string(),
        available_models: vec![default_model.to_string()],
        timeout_sec: 15,
        capabilities: ProviderCapabilities::for_kind(kind),
        has_api_key: false,
        masked_api_key: None,
        cli_command: None,
        cli_args_template: None,
        extra_headers: None,
        updated_at: chrono::Utc::now().to_rfc3339(),
    }
}

fn make_image_input(image_path: &Path, style_bias: StyleBias, model: &str) -> ProviderReverseInput {
    ProviderReverseInput {
        request_id: "req-test-img".to_string(),
        media_kind: MediaKind::Image,
        style_bias,
        model: model.to_string(),
        notes: Some("突出玻璃反光与暮色层次".to_string()),
        width: Some(1920),
        height: Some(1080),
        duration_sec: None,
        original_filename: Some("coastal_pavilion.png".to_string()),
        image_assets: vec![ProviderMediaAsset {
            path: image_path.to_path_buf(),
            relative_path: "media/2026-12/coastal_pavilion.png".to_string(),
            mime_type: "image/png".to_string(),
            label: Some("original_image".to_string()),
        }],
        contact_sheet_used: false,
        native_video: None,
        refine_context: None,
    }
}

// =============================================================================
// 1. MockProvider tests
// =============================================================================

#[tokio::test]
async fn mock_provider_covers_image_video_styles_and_refinement() {
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "sample.png");
    let provider = MockProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(PROVIDER_ID_MOCK, ProviderKind::Mock, None, "mock-v1"),
        api_key: None,
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let test_res = provider
        .test_connection(&ctx, None)
        .await
        .expect("mock test_connection");
    assert!(test_res.ok);

    let model_list = provider.list_models(&ctx).await.expect("mock list_models");
    assert!(!model_list.from_remote);
    assert!(model_list.models.contains(&"mock-v1".to_string()));

    let styles = [
        StyleBias::Photorealistic,
        StyleBias::Anime,
        StyleBias::Render3d,
        StyleBias::Cinematic,
    ];
    for kind in [MediaKind::Image, MediaKind::Video] {
        for style in styles {
            let mut input = make_image_input(&png, style, "mock-v1");
            input.media_kind = kind;
            input.duration_sec = if kind == MediaKind::Video {
                Some(12.0)
            } else {
                None
            };
            let out = provider
                .reverse(&ctx, &input)
                .await
                .expect("mock reverse should succeed");
            assert!(!out.parsed.prompt_en.is_empty());
            assert!(!out.parsed.prompt_zh.is_empty());
            assert!(out.parsed.structured_tags.material.is_some());
            assert!(out.parsed.target_presets.midjourney.is_some());
            assert!(out.parsed.target_presets.sora.is_some());
        }
    }

    // Refinement mode
    let initial = provider
        .reverse(&ctx, &make_image_input(&png, StyleBias::Cinematic, "mock-v1"))
        .await
        .expect("initial mock");
    let prev_result = ReverseResult {
        request_id: "req-1".to_string(),
        title: initial.parsed.title,
        modality: MediaKind::Image,
        source_type: origicue_desktop_lib::models::PromptSourceType::ReverseImage,
        target_model: initial.parsed.target_model,
        style_bias: StyleBias::Cinematic,
        prompt_en: initial.parsed.prompt_en,
        prompt_zh: initial.parsed.prompt_zh,
        negative_prompt: initial.parsed.negative_prompt,
        structured_tags: initial.parsed.structured_tags,
        target_presets: initial.parsed.target_presets,
        tags: initial.parsed.tags,
        media_path: "media/2026-12/sample.png".to_string(),
        media_absolute_path: png.to_string_lossy().to_string(),
        thumbnail_path: None,
        thumbnail_absolute_path: None,
        keyframe_paths: vec![],
        duration_sec: None,
        width: Some(32),
        height: Some(24),
        provider_id: PROVIDER_ID_MOCK.to_string(),
        provider_kind: ProviderKind::Mock,
        model_used: "mock-v1".to_string(),
        elapsed_ms: 10,
        notice: None,
    };

    let mut refine_input = make_image_input(&png, StyleBias::Cinematic, "mock-v1");
    refine_input.refine_context = Some(RefineContext {
        previous: prev_result,
        instruction: "更强调胶片颗粒与暖色逆光".to_string(),
    });
    let refined = provider
        .reverse(&ctx, &refine_input)
        .await
        .expect("refined mock");
    assert!(refined.parsed.prompt_zh.contains("更强调胶片颗粒与暖色逆光"));
    assert!(refined.parsed.tags.contains(&"精修迭代".to_string()));
}

// =============================================================================
// 2. OpenAiCompatibleProvider tests (wiremock)
// =============================================================================

#[tokio::test]
async fn openai_compatible_supports_keyless_local_loopback_and_models_list() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "ollama.png");

    Mock::given(method("GET"))
        .and(path("/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [
                { "id": "llava:13b" },
                { "id": "qwen2.5vl:7b" }
            ]
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [
                { "message": { "content": SAMPLE_REVERSE_JSON } }
            ]
        })))
        .mount(&server)
        .await;

    let provider = OpenAiCompatibleProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "qwen2.5vl:7b",
        ),
        api_key: None, // Local loopback (127.0.0.1) must work without API Key
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let models = provider.list_models(&ctx).await.expect("list_models");
    assert!(models.from_remote);
    assert_eq!(models.models, vec!["llava:13b", "qwen2.5vl:7b"]);

    let test_res = provider
        .test_connection(&ctx, Some("qwen2.5vl:7b"))
        .await
        .expect("test_connection");
    assert!(test_res.ok);

    let out = provider
        .reverse(&ctx, &make_image_input(&png, StyleBias::Photorealistic, "qwen2.5vl:7b"))
        .await
        .expect("keyless local reverse should succeed");
    assert_eq!(out.parsed.title, "黄昏海滨赛博建筑摄影");

    // Verify no Authorization header was sent when api_key is None
    let requests = server.received_requests().await.expect("received requests");
    for req in &requests {
        assert!(!req.headers.contains_key("authorization"));
    }
}

#[tokio::test]
async fn openai_compatible_sends_bearer_header_and_falls_back_on_400_response_format() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "fallback.png");
    let fake_key = "sk-test-openai-secret-9876543210abcd";

    // First call rejects `response_format` with 400
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", format!("Bearer {fake_key}").as_str()))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": { "message": "response_format json_object is not supported for this model" }
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Second call (fallback without response_format) succeeds
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", format!("Bearer {fake_key}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [
                { "message": { "content": format!("```json\n{SAMPLE_REVERSE_JSON}\n```") } }
            ]
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    let provider = OpenAiCompatibleProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "gpt-4o-mini",
        ),
        api_key: Some(fake_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let out = provider
        .reverse(&ctx, &make_image_input(&png, StyleBias::Cinematic, "gpt-4o-mini"))
        .await
        .expect("400 response_format fallback should succeed");
    assert_eq!(out.parsed.title, "黄昏海滨赛博建筑摄影");

    let requests = server.received_requests().await.expect("requests");
    assert_eq!(requests.len(), 2);
    let first_body: Value = serde_json::from_slice(&requests[0].body).expect("json 1");
    let second_body: Value = serde_json::from_slice(&requests[1].body).expect("json 2");
    assert!(first_body.get("response_format").is_some());
    assert!(second_body.get("response_format").is_none());
}

#[tokio::test]
async fn openai_compatible_retries_on_429_and_500_and_supports_cancellation() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "retry.png");

    // 1st attempt: 429; 2nd attempt: 500; 3rd attempt: 200
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("rate limited"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500).set_body_string("transient server error"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{ "message": { "content": SAMPLE_REVERSE_JSON } }]
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    let provider = OpenAiCompatibleProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "gpt-4o-mini",
        ),
        api_key: Some("sk-test-retry-secret-1234567890".to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let out = provider
        .reverse(&ctx, &make_image_input(&png, StyleBias::Photorealistic, "gpt-4o-mini"))
        .await
        .expect("bounded retry should recover on 3rd attempt");
    assert_eq!(out.parsed.title, "黄昏海滨赛博建筑摄影");
    assert_eq!(
        server.received_requests().await.expect("requests").len(),
        3
    );

    // Cancellation during delayed HTTP request
    let slow_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(5))
                .set_body_json(json!({
                    "choices": [{ "message": { "content": SAMPLE_REVERSE_JSON } }]
                })),
        )
        .mount(&slow_server)
        .await;

    let cancel = CancelToken::new();
    let cancel_trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        cancel_trigger.cancel();
    });

    let slow_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(slow_server.uri()),
            "gpt-4o-mini",
        ),
        api_key: Some("sk-test-cancel-secret-1234567890".to_string()),
        settings: AppSettings::default(),
        cancel,
    };

    let err = provider
        .reverse(
            &slow_ctx,
            &make_image_input(&png, StyleBias::Photorealistic, "gpt-4o-mini"),
        )
        .await
        .expect_err("cancelled request must error");
    assert_eq!(err.code, ErrorCode::Cancelled);
}

// =============================================================================
// 3. GeminiProvider tests (Interactions API + Files API + Model Guard)
// =============================================================================

#[test]
fn gemini_model_guard_blocks_deprecated_models_and_defaults_to_hydrogen() {
    assert_eq!(DEFAULT_GEMINI_MODEL, "gemini-4-hydrogen");

    for old in [
        "gemini-1.5-pro",
        "gemini-1.5-flash",
        "gemini-2.0-flash",
        "gemini-2.5-pro",
        "gemini-2.5-flash",
        "gemini-3-pro-preview",
        "gemini-3.5-flash",
        "gemini-3.7-flash",
        "gemini-4-argon",
    ] {
        assert!(is_deprecated_gemini_model(old), "{old} should be deprecated");
        let (safe, replaced) = sanitize_gemini_model(old);
        assert_eq!(safe, DEFAULT_GEMINI_MODEL);
        assert_eq!(replaced.as_deref(), Some(old));
    }

    let (ok_model, replaced) = sanitize_gemini_model("gemini-4-neon");
    assert_eq!(ok_model, "gemini-4-neon");
    assert!(replaced.is_none());

    let (empty_fallback, _) = sanitize_gemini_model("");
    assert_eq!(empty_fallback, DEFAULT_GEMINI_MODEL);

    // Same-origin / googleapis upload URL security validation (SSRF & key-leak guard)
    assert!(validate_gemini_upload_url(
        "https://generativelanguage.googleapis.com/upload/v1beta/files?upload_id=1",
        "https://generativelanguage.googleapis.com"
    )
    .is_ok());
    assert!(validate_gemini_upload_url(
        "http://127.0.0.1:18080/upload-session/1",
        "http://127.0.0.1:18080"
    )
    .is_ok());
    assert!(validate_gemini_upload_url(
        "https://evil.example.com/steal",
        "https://generativelanguage.googleapis.com"
    )
    .is_err());
    assert!(validate_gemini_upload_url(
        "http://generativelanguage.googleapis.com/upload",
        "https://generativelanguage.googleapis.com"
    )
    .is_err());
    assert!(validate_gemini_upload_url(
        "https://user:pass@generativelanguage.googleapis.com/upload",
        "https://generativelanguage.googleapis.com"
    )
    .is_err());
}

#[tokio::test]
async fn gemini_interactions_uses_header_auth_never_url_query_and_substitutes_legacy_model() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "gemini_img.png");
    let fake_key = "AIzaSyOrigiCueTestKey000111222333";

    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .and(header("x-goog-api-key", fake_key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models": [
                { "name": "models/gemini-4-hydrogen" },
                { "name": "models/gemini-4-neon" },
                { "name": "models/gemini-2.0-flash" },
                { "name": "models/gemini-1.5-pro" },
                { "name": "models/text-embedding-004" }
            ]
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .and(header("x-goog-api-key", fake_key))
        .and(header("api-revision", GEMINI_API_REVISION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "completed",
            "output_text": SAMPLE_REVERSE_JSON
        })))
        .mount(&server)
        .await;

    let provider = GeminiProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_GEMINI,
            ProviderKind::Gemini,
            Some(server.uri()),
            DEFAULT_GEMINI_MODEL,
        ),
        api_key: Some(fake_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    // Verify /v1beta/models filters out deprecated models
    let models = provider.list_models(&ctx).await.expect("gemini list_models");
    assert!(models.from_remote);
    assert_eq!(models.models, vec!["gemini-4-hydrogen", "gemini-4-neon"]);

    // Pass deprecated model -> auto-replaced with gemini-4-hydrogen
    let out = provider
        .reverse(&ctx, &make_image_input(&png, StyleBias::Photorealistic, "gemini-2.0-flash"))
        .await
        .expect("gemini interactions should succeed");
    assert_eq!(out.model_used, DEFAULT_GEMINI_MODEL);
    assert!(out
        .notice
        .as_deref()
        .unwrap_or("")
        .contains("gemini-2.0-flash"));
    assert_eq!(out.parsed.title, "黄昏海滨赛博建筑摄影");

    let requests = server.received_requests().await.expect("requests");
    for req in &requests {
        // API key must NEVER appear in URL query string
        let query = req.url.query().unwrap_or("");
        assert!(!query.contains("key="), "URL must never carry ?key=");
        assert!(!req.url.as_str().contains(fake_key));
    }

    let interaction_req = requests
        .iter()
        .find(|r| r.url.path() == "/v1/interactions")
        .expect("interactions request");
    let body: Value = serde_json::from_slice(&interaction_req.body).expect("json body");
    assert_eq!(body["model"], DEFAULT_GEMINI_MODEL);
    assert_eq!(body["generation_config"]["thinking_level"], "low");
    assert!(body["generation_config"].get("temperature").is_none());
    assert_eq!(body["response_format"]["mime_type"], "application/json");
}

#[tokio::test]
async fn gemini_files_api_resumable_upload_polls_active_infers_and_deletes_remote_file() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let video_file = create_temp_fake_video(dir.path(), "clip.mov", 128);
    let fake_key = "AIzaSyOrigiCueFilesApiTest999888777";
    let upload_session_url = format!("{}/upload-session/abc123", server.uri());

    // Step 1: Initiate resumable upload
    Mock::given(method("POST"))
        .and(path("/upload/v1beta/files"))
        .and(header("x-goog-api-key", fake_key))
        .and(header("x-goog-upload-protocol", "resumable"))
        .and(header("x-goog-upload-command", "start"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-goog-upload-url", upload_session_url.as_str()),
        )
        .expect(1)
        .mount(&server)
        .await;

    // Step 2: Upload bytes and finalize -> starts in PROCESSING
    // Note: wiremock splits comma-delimited header values in `header(...)`, so we match
    // presence here and assert the exact raw `"upload, finalize"` header on received_requests below.
    Mock::given(method("POST"))
        .and(path("/upload-session/abc123"))
        .and(header("x-goog-api-key", fake_key))
        .and(header_exists("x-goog-upload-command"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "file": {
                "name": "files/mock-video-001",
                "uri": "https://generativelanguage.googleapis.com/v1beta/files/mock-video-001",
                "mimeType": "video/mov",
                "state": "PROCESSING"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Step 3a: First poll still PROCESSING
    Mock::given(method("GET"))
        .and(path("/v1beta/files/mock-video-001"))
        .and(header("x-goog-api-key", fake_key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "files/mock-video-001",
            "state": "PROCESSING"
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Step 3b: Second poll ACTIVE
    Mock::given(method("GET"))
        .and(path("/v1beta/files/mock-video-001"))
        .and(header("x-goog-api-key", fake_key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "files/mock-video-001",
            "uri": "https://generativelanguage.googleapis.com/v1beta/files/mock-video-001",
            "mimeType": "video/mov",
            "state": "ACTIVE"
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Step 4: Interactions inference using steps[].content[] response format
    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .and(header("x-goog-api-key", fake_key))
        .and(header("api-revision", GEMINI_API_REVISION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "completed",
            "steps": [
                {
                    "type": "model_output",
                    "content": [
                        { "type": "text", "text": SAMPLE_REVERSE_JSON }
                    ]
                }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Step 5: Guaranteed DELETE cleanup
    Mock::given(method("DELETE"))
        .and(path("/v1beta/files/mock-video-001"))
        .and(header("x-goog-api-key", fake_key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&server)
        .await;

    // Force Files API path for small test video (inline_limit_bytes = 16)
    let provider = GeminiProvider::with_test_tuning(16, Duration::from_millis(15));
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_GEMINI,
            ProviderKind::Gemini,
            Some(server.uri()),
            DEFAULT_GEMINI_MODEL,
        ),
        api_key: Some(fake_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let input = ProviderReverseInput {
        request_id: "req-gemini-video".to_string(),
        media_kind: MediaKind::Video,
        style_bias: StyleBias::Cinematic,
        model: DEFAULT_GEMINI_MODEL.to_string(),
        notes: None,
        width: Some(1920),
        height: Some(1080),
        duration_sec: Some(15.0),
        original_filename: Some("clip.mov".to_string()),
        image_assets: vec![],
        contact_sheet_used: false,
        native_video: Some(ProviderMediaAsset {
            path: video_file,
            relative_path: "media/2026-12/clip.mov".to_string(),
            mime_type: "video/quicktime".to_string(),
            label: Some("native_video".to_string()),
        }),
        refine_context: None,
    };

    let out = provider
        .reverse(&ctx, &input)
        .await
        .expect("Gemini Files API flow should succeed");
    assert_eq!(out.parsed.title, "黄昏海滨赛博建筑摄影");

    // Verify upload finalize header and interactions body (video URI + video/quicktime -> video/mov)
    let requests = server.received_requests().await.expect("requests");
    let finalize_req = requests
        .iter()
        .find(|r| r.url.path() == "/upload-session/abc123")
        .expect("upload finalize request");
    assert_eq!(
        finalize_req
            .headers
            .get("x-goog-upload-command")
            .and_then(|v| v.to_str().ok()),
        Some("upload, finalize")
    );
    let interaction_req = requests
        .iter()
        .find(|r| r.url.path() == "/v1/interactions")
        .expect("interactions request");
    let body: Value = serde_json::from_slice(&interaction_req.body).expect("json");
    let video_block = &body["input"][1];
    assert_eq!(video_block["type"], "video");
    assert_eq!(
        video_block["uri"],
        "https://generativelanguage.googleapis.com/v1beta/files/mock-video-001"
    );
    assert_eq!(video_block["mime_type"], "video/mov");

    // wiremock verifies all .expect(1) assertions including DELETE cleanup when server drops
}

// =============================================================================
// 4. AnthropicProvider tests (wiremock)
// =============================================================================

#[tokio::test]
async fn anthropic_sends_required_headers_for_image_and_video_contact_sheet() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let img_path = create_temp_png(dir.path(), "frame.png");
    let sheet_path = create_temp_png(dir.path(), "contact_sheet.png");
    let fake_key = "sk-ant-api03-origicue-test-secret-000111222";

    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(header("x-api-key", fake_key))
        .and(header("anthropic-version", ANTHROPIC_API_VERSION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{ "id": "claude-sonnet-4-20250514" }]
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", fake_key))
        .and(header("anthropic-version", ANTHROPIC_API_VERSION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [
                { "type": "text", "text": SAMPLE_REVERSE_JSON }
            ]
        })))
        .mount(&server)
        .await;

    let provider = AnthropicProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_ANTHROPIC,
            ProviderKind::Anthropic,
            Some(server.uri()),
            "claude-sonnet-4-20250514",
        ),
        api_key: Some(fake_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };

    let models = provider.list_models(&ctx).await.expect("anthropic models");
    assert_eq!(models.models, vec!["claude-sonnet-4-20250514"]);

    // 1. Single image reverse
    let img_out = provider
        .reverse(
            &ctx,
            &make_image_input(&img_path, StyleBias::Photorealistic, "claude-sonnet-4-20250514"),
        )
        .await
        .expect("anthropic image reverse");
    assert_eq!(img_out.parsed.title, "黄昏海滨赛博建筑摄影");

    // 2. Video via contact sheet + keyframe (base64 images)
    let video_input = ProviderReverseInput {
        request_id: "req-anth-vid".to_string(),
        media_kind: MediaKind::Video,
        style_bias: StyleBias::Cinematic,
        model: "claude-sonnet-4-20250514".to_string(),
        notes: None,
        width: Some(1280),
        height: Some(720),
        duration_sec: Some(20.0),
        original_filename: Some("demo.mp4".to_string()),
        image_assets: vec![
            ProviderMediaAsset {
                path: sheet_path,
                relative_path: "cache/kf-1/contact_sheet.png".to_string(),
                mime_type: "image/png".to_string(),
                label: Some("contact_sheet".to_string()),
            },
            ProviderMediaAsset {
                path: img_path,
                relative_path: "cache/kf-1/frame_01.png".to_string(),
                mime_type: "image/png".to_string(),
                label: Some("keyframe_1".to_string()),
            },
        ],
        contact_sheet_used: true,
        native_video: None,
        refine_context: None,
    };

    let vid_out = provider
        .reverse(&ctx, &video_input)
        .await
        .expect("anthropic video contact-sheet reverse");
    assert_eq!(vid_out.parsed.title, "黄昏海滨赛博建筑摄影");

    let requests = server.received_requests().await.expect("requests");
    let msg_reqs: Vec<_> = requests
        .iter()
        .filter(|r| r.url.path() == "/v1/messages")
        .collect();
    assert_eq!(msg_reqs.len(), 2);

    let vid_body: Value = serde_json::from_slice(&msg_reqs[1].body).expect("json");
    let blocks = vid_body["messages"][0]["content"]
        .as_array()
        .expect("content blocks");
    // 2 base64 image blocks (contact sheet + keyframe) + 1 text block
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0]["type"], "image");
    assert_eq!(blocks[0]["source"]["type"], "base64");
    assert_eq!(blocks[1]["type"], "image");
    assert_eq!(blocks[2]["type"], "text");
}

// =============================================================================
// 5. ClipboardBridgeProvider tests
// =============================================================================

#[tokio::test]
async fn clipboard_bridge_packages_prompt_and_parses_tolerant_json() {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");
    let png = create_temp_png(dir.path(), "source.png");
    let (rel_path, _) = storage::copy_file_to_media(&state, &png, "png").expect("copy to media");

    let pkg = prepare_clipboard_package(
        None,
        &state,
        &ClipboardBridgePreparePayload {
            media_path: rel_path.clone(),
            media_kind: MediaKind::Image,
            style_bias: StyleBias::Anime,
            notes: Some("保留手绘云层质感".to_string()),
            contact_sheet_path: None,
            copy_to_clipboard: Some(false),
        },
    )
    .expect("prepare clipboard package");
    assert!(pkg.prompt_text.contains("promptEn"));
    assert!(pkg.prompt_text.contains("保留手绘云层质感"));
    assert!(!pkg.copied_to_clipboard);
    assert!(Path::new(&pkg.media_absolute_path).exists());

    // Tolerant parsing with fenced JSON + trailing comma
    let fenced_reply = format!(
        "这是我根据图片生成的反推结果：\n```json\n{}\n```",
        SAMPLE_REVERSE_JSON.replace("\"35mm\"]", "\"35mm\",]")
    );
    let parsed = parse_clipboard_response(
        None,
        &state,
        &ClipboardBridgeParsePayload {
            raw_text: Some(fenced_reply),
            media_path: rel_path.clone(),
            media_kind: MediaKind::Image,
            style_bias: StyleBias::Anime,
            provider_id: Some(PROVIDER_ID_CLIPBOARD.to_string()),
        },
    )
    .expect("parse clipboard response");
    assert_eq!(parsed.title, "黄昏海滨赛博建筑摄影");
    assert_eq!(parsed.provider_kind, ProviderKind::ClipboardBridge);

    // Invalid response must fail while preserving raw_output
    let bad_reply = "无法生成 JSON，仅返回普通描述。";
    let err = parse_clipboard_response(
        None,
        &state,
        &ClipboardBridgeParsePayload {
            raw_text: Some(bad_reply.to_string()),
            media_path: rel_path,
            media_kind: MediaKind::Image,
            style_bias: StyleBias::Anime,
            provider_id: None,
        },
    )
    .expect_err("invalid clipboard reply must fail");
    assert_eq!(err.code, ErrorCode::ProviderResponseInvalid);
    assert_eq!(err.raw_output.as_deref(), Some(bad_reply));

    let provider = ClipboardBridgeProvider::new();
    let ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_CLIPBOARD,
            ProviderKind::ClipboardBridge,
            None,
            "manual-clipboard",
        ),
        api_key: None,
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    assert!(provider.test_connection(&ctx, None).await.expect("test").ok);
}

// =============================================================================
// 6. CliBridgeProvider security & feature-gate tests
// =============================================================================

#[tokio::test]
async fn cli_bridge_is_disabled_by_default_and_blocks_shell_injection() {
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "cli.png");
    let provider = CliBridgeProvider::new();

    // Default AppSettings has enable_experimental_cli_bridge == false
    let disabled_ctx = ProviderCallContext {
        config: make_provider_config(PROVIDER_ID_CLI, ProviderKind::CliBridge, None, "local-cli"),
        api_key: None,
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    assert!(!disabled_ctx.settings.enable_experimental_cli_bridge);
    assert_eq!(
        ensure_cli_bridge_enabled(&disabled_ctx)
            .expect_err("disabled by default")
            .code,
        ErrorCode::FeatureDisabled
    );
    assert_eq!(
        provider
            .reverse(&disabled_ctx, &make_image_input(&png, StyleBias::Photorealistic, "local-cli"))
            .await
            .expect_err("reverse must fail when disabled")
            .code,
        ErrorCode::FeatureDisabled
    );
    assert_eq!(
        provider
            .test_connection(&disabled_ctx, None)
            .await
            .expect_err("test_connection must fail when disabled")
            .code,
        ErrorCode::FeatureDisabled
    );

    // Command validation strictly blocks shell wrappers & injection metacharacters
    for forbidden in [
        "cmd",
        "cmd.exe",
        r"C:\Windows\System32\cmd.exe",
        "powershell",
        "powershell.exe",
        "pwsh",
        "sh",
        "bash",
        "ollama.exe && calc.exe",
        "ollama.exe | whoami",
        "ollama.exe; rm -rf /",
        "ollama.exe > out.txt",
        "ollama.exe `whoami`",
    ] {
        let err = validate_cli_command(Some(forbidden))
            .expect_err(&format!("must reject forbidden CLI command: {forbidden}"));
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    let safe = validate_cli_command(Some(r"C:\Tools\ollama\ollama.exe")).expect("safe binary");
    assert_eq!(safe, r"C:\Tools\ollama\ollama.exe");

    let rendered = render_cli_args(
        &[
            "run".to_string(),
            "{{model}}".to_string(),
            "--image".to_string(),
            "{{media_path}}".to_string(),
            "{{prompt}}".to_string(),
        ],
        "describe image",
        r"C:\data\test.png",
        "llava",
    );
    assert_eq!(
        rendered,
        vec!["run", "llava", "--image", r"C:\data\test.png", "describe image"]
    );
}

// =============================================================================
// 7. Secret redaction across all HTTP providers
// =============================================================================

#[tokio::test]
async fn error_outputs_never_leak_api_keys_across_providers() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "redact.png");

    let openai_key = "sk-proj-origicue-leaktest-openai-999999999999";
    let gemini_key = "AIzaSyOrigiCueLeakTestGemini888888888888";
    let anthropic_key = "sk-ant-origicue-leaktest-claude-777777777777";

    // Mock servers intentionally echo the submitted key back in 401 error bodies
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": { "message": format!("Invalid API key provided: {openai_key}") }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "error": { "message": format!("API key {gemini_key} rejected for x-goog-api-key: {gemini_key}") }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": { "message": format!("Unauthorized x-api-key={anthropic_key}") }
        })))
        .mount(&server)
        .await;

    let assert_redacted = |err: &origicue_desktop_lib::error::AppError, secret: &str| {
        assert!(!err.message.contains(secret), "message leaked secret");
        assert!(
            !err.details.as_deref().unwrap_or("").contains(secret),
            "details leaked secret"
        );
        assert!(
            !err.raw_output.as_deref().unwrap_or("").contains(secret),
            "raw_output leaked secret"
        );
        assert!(!err.to_string().contains(secret), "Display leaked secret");
    };

    // OpenAI
    let oa_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "gpt-4o-mini",
        ),
        api_key: Some(openai_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let oa_err = OpenAiCompatibleProvider::new()
        .reverse(&oa_ctx, &make_image_input(&png, StyleBias::Photorealistic, "gpt-4o-mini"))
        .await
        .expect_err("401 must error");
    assert_eq!(oa_err.code, ErrorCode::ProviderAuthFailed);
    assert_redacted(&oa_err, openai_key);

    // Gemini
    let gm_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_GEMINI,
            ProviderKind::Gemini,
            Some(server.uri()),
            DEFAULT_GEMINI_MODEL,
        ),
        api_key: Some(gemini_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let gm_err = GeminiProvider::new()
        .reverse(&gm_ctx, &make_image_input(&png, StyleBias::Photorealistic, DEFAULT_GEMINI_MODEL))
        .await
        .expect_err("403 must error");
    assert_eq!(gm_err.code, ErrorCode::ProviderAuthFailed);
    assert_redacted(&gm_err, gemini_key);

    // Anthropic
    let an_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_ANTHROPIC,
            ProviderKind::Anthropic,
            Some(server.uri()),
            "claude-sonnet-4-20250514",
        ),
        api_key: Some(anthropic_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let an_err = AnthropicProvider::new()
        .reverse(
            &an_ctx,
            &make_image_input(&png, StyleBias::Photorealistic, "claude-sonnet-4-20250514"),
        )
        .await
        .expect_err("401 must error");
    assert_eq!(an_err.code, ErrorCode::ProviderAuthFailed);
    assert_redacted(&an_err, anthropic_key);
}
