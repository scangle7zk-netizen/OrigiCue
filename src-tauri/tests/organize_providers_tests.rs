//! Integration tests for manually-triggered AI knowledge organization:
//! tolerant JSON parsing (`parse_organize_output`), all 6 Provider `organize` adapters
//! via `wiremock`, end-to-end Mock organize + batch organize + cancellation + one-click undo.

use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    AppSettings, BatchOrganizeKnowledgeRequest, ClipboardOrganizeParsePayload,
    ClipboardOrganizePreparePayload, CreateKnowledgeItemPayload, KnowledgeCaptureSource,
    KnowledgeItem, KnowledgeItemKind, KnowledgeItemStatus, OrganizeKnowledgeRequest,
    OrganizeResult, ProviderCapabilities, ProviderConfig, ProviderKind, DEFAULT_GEMINI_MODEL,
    PROVIDER_ID_ANTHROPIC, PROVIDER_ID_CLI, PROVIDER_ID_CLIPBOARD, PROVIDER_ID_GEMINI,
    PROVIDER_ID_MOCK, PROVIDER_ID_OPENAI,
};
use origicue_desktop_lib::providers::anthropic::{AnthropicProvider, ANTHROPIC_API_VERSION};
use origicue_desktop_lib::providers::cli_bridge::CliBridgeProvider;
use origicue_desktop_lib::providers::clipboard_bridge::{
    parse_clipboard_organize, prepare_clipboard_organize,
};
use origicue_desktop_lib::providers::gemini::{GeminiProvider, GEMINI_API_REVISION};
use origicue_desktop_lib::providers::mock::MockProvider;
use origicue_desktop_lib::providers::openai_compatible::OpenAiCompatibleProvider;
use origicue_desktop_lib::providers::organize::{
    execute_batch_organize, execute_organize_item, execute_undo_organize,
};
use origicue_desktop_lib::providers::parser::parse_organize_output;
use origicue_desktop_lib::providers::traits::{
    ProviderCallContext, ProviderMediaAsset, ProviderOrganizeInput, ReverseProvider,
};
use origicue_desktop_lib::state::{AppState, CancelToken};

const SAMPLE_ORGANIZE_JSON: &str = r#"{
  "title": "Rust 异步流控与背压设计笔记",
  "summary": "总结 Tokio 异步通道与有界背压队列的设计原则，适用于桌面端高吞吐任务调度。",
  "categoryName": "技术与开发",
  "tags": ["Rust", "Tokio", "异步架构"],
  "suggestedKind": "note"
}"#;

fn sample_categories() -> Vec<String> {
    vec![
        "产品与点子".to_string(),
        "技术与开发".to_string(),
        "视觉与设计".to_string(),
        "AI 提示词".to_string(),
        "文章与工具".to_string(),
        "学习摘录".to_string(),
        "随想待办".to_string(),
    ]
}

fn create_temp_png(dir: &Path, filename: &str) -> std::path::PathBuf {
    let file_path = dir.join(filename);
    let img = RgbaImage::from_pixel(20, 20, Rgba([50, 180, 120, 255]));
    DynamicImage::ImageRgba8(img)
        .save_with_format(&file_path, ImageFormat::Png)
        .expect("write temp png");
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

fn make_sample_item(title: &str, content: &str) -> KnowledgeItem {
    KnowledgeItem {
        id: "ki-test-1".to_string(),
        kind: KnowledgeItemKind::Note,
        title: title.to_string(),
        content: content.to_string(),
        summary: String::new(),
        source_url: Some("https://tokio.rs/tokio/tutorial".to_string()),
        source_domain: Some("tokio.rs".to_string()),
        link_metadata: None,
        status: KnowledgeItemStatus::Inbox,
        category_id: None,
        category_name: None,
        tags: vec![],
        media: vec![],
        captured_via: KnowledgeCaptureSource::MainBar,
        pinned: false,
        favorite: false,
        organized_by: None,
        organized_at: None,
        pre_organize_snapshot: None,
        has_undo_snapshot: false,
        source_project_prompt_id: None,
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
    }
}

// =============================================================================
// 1. Tolerant organize JSON parser tests
// =============================================================================

#[test]
fn parse_organize_output_handles_fences_trailing_commas_category_guard_and_redaction() {
    let cats = sample_categories();
    let existing_tags = vec!["Rust".to_string(), "异步架构".to_string()];

    // 1. Fenced JSON + trailing commas + invented category falls back to "随想待办"
    let raw = r#"以下为整理结果：
```json
{
  "title": "未知分类测试标题",
  "summary": "验证模型自造分类时强制回退至随想待办，绝不新建分类。",
  "categoryName": "火星殖民计划",
  "tags": ["rust", "新标签", ],
  "suggestedKind": "note",
}
```"#;
    let parsed = parse_organize_output(raw, &cats, &existing_tags, KnowledgeItemKind::Note)
        .expect("fenced organize JSON with trailing comma should parse");
    assert_eq!(parsed.category_name, "随想待办");
    // Case-insensitive reuse of existing tag "Rust"
    assert_eq!(parsed.tags[0], "Rust");
    assert_eq!(parsed.tags[1], "新标签");

    // 2. Invalid JSON preserves secret-redacted raw_output
    let broken = "无法解析，意外回显 sk-proj-origicue-organize-secret-999999999";
    let err = parse_organize_output(broken, &cats, &existing_tags, KnowledgeItemKind::Note)
        .expect_err("invalid organize JSON must fail");
    assert_eq!(err.code, ErrorCode::ProviderResponseInvalid);
    let raw_out = err.raw_output.as_deref().unwrap_or("");
    assert!(!raw_out.contains("sk-proj-origicue-organize-secret-999999999"));
    assert!(raw_out.contains("[REDACTED_KEY]"));
}

// =============================================================================
// 2. Provider `organize` adapters (OpenAI / Gemini / Anthropic / Clipboard / CLI)
// =============================================================================

#[tokio::test]
async fn openai_gemini_anthropic_cli_organize_adapters_construct_valid_requests() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().expect("tempdir");
    let png = create_temp_png(dir.path(), "attach.png");
    let cats = sample_categories();
    let item = make_sample_item("", "研究 Tokio channel 背压与 Rustls 零拷贝流式传输。");

    let make_input = |model: &str, with_image: bool| ProviderOrganizeInput {
        request_id: "org-adapter-test".to_string(),
        item: item.clone(),
        existing_categories: cats.clone(),
        existing_tags: vec!["Rust".to_string()],
        model: model.to_string(),
        instruction: Some("优先归入技术与开发".to_string()),
        overwrite_title: false,
        image_assets: if with_image {
            vec![ProviderMediaAsset {
                path: png.clone(),
                relative_path: "media/2026-12/attach.png".to_string(),
                mime_type: "image/png".to_string(),
                label: None,
            }]
        } else {
            vec![]
        },
    };

    // 1. OpenAI Compatible (keyless local + keyed multimodal)
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{ "message": { "content": SAMPLE_ORGANIZE_JSON } }]
        })))
        .mount(&server)
        .await;

    let oa_provider = OpenAiCompatibleProvider::new();
    let oa_local_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "qwen2.5vl:7b",
        ),
        api_key: None,
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let oa_local = oa_provider
        .organize(&oa_local_ctx, &make_input("qwen2.5vl:7b", false))
        .await
        .expect("keyless local openai organize");
    assert_eq!(oa_local.result.category_name, "技术与开发");

    let oa_key = "sk-test-openai-org-1234567890abcdef";
    let oa_keyed_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_OPENAI,
            ProviderKind::OpenaiCompatible,
            Some(server.uri()),
            "gpt-4o-mini",
        ),
        api_key: Some(oa_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let oa_mm = oa_provider
        .organize(&oa_keyed_ctx, &make_input("gpt-4o-mini", true))
        .await
        .expect("keyed multimodal openai organize");
    assert_eq!(oa_mm.result.title, "Rust 异步流控与背压设计笔记");

    // 2. Gemini Interactions API (`POST /v1/interactions`, `x-goog-api-key`, `gemini-4-hydrogen`, schema enum)
    let gm_key = "AIzaSyOrigiCueOrganizeTestKey123456";
    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .and(header("x-goog-api-key", gm_key))
        .and(header("api-revision", GEMINI_API_REVISION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "completed",
            "output_text": SAMPLE_ORGANIZE_JSON
        })))
        .mount(&server)
        .await;

    let gm_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_GEMINI,
            ProviderKind::Gemini,
            Some(server.uri()),
            DEFAULT_GEMINI_MODEL,
        ),
        api_key: Some(gm_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let gm_out = GeminiProvider::new()
        .organize(&gm_ctx, &make_input(DEFAULT_GEMINI_MODEL, true))
        .await
        .expect("gemini organize");
    assert_eq!(gm_out.model_used, DEFAULT_GEMINI_MODEL);
    assert_eq!(gm_out.result.category_name, "技术与开发");

    // 3. Anthropic Messages API (`POST /v1/messages`, `x-api-key`, `anthropic-version`)
    let an_key = "sk-ant-origicue-organize-1234567890";
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", an_key))
        .and(header("anthropic-version", ANTHROPIC_API_VERSION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [{ "type": "text", "text": SAMPLE_ORGANIZE_JSON }]
        })))
        .mount(&server)
        .await;

    let an_ctx = ProviderCallContext {
        config: make_provider_config(
            PROVIDER_ID_ANTHROPIC,
            ProviderKind::Anthropic,
            Some(server.uri()),
            "claude-sonnet-4-20250514",
        ),
        api_key: Some(an_key.to_string()),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let an_out = AnthropicProvider::new()
        .organize(&an_ctx, &make_input("claude-sonnet-4-20250514", true))
        .await
        .expect("anthropic organize");
    assert_eq!(an_out.result.category_name, "技术与开发");

    // Verify Gemini request carried categoryName enum schema and NEVER ?key= in URL
    let requests = server.received_requests().await.expect("requests");
    let gm_req = requests
        .iter()
        .find(|r| r.url.path() == "/v1/interactions")
        .expect("gemini organize request");
    assert!(!gm_req.url.as_str().contains("key="));
    let gm_body: Value = serde_json::from_slice(&gm_req.body).expect("gm json");
    assert_eq!(gm_body["model"], DEFAULT_GEMINI_MODEL);
    let cat_enum = gm_body["response_format"]["schema"]["properties"]["categoryName"]["enum"]
        .as_array()
        .expect("categoryName enum");
    assert!(cat_enum.iter().any(|v| v == "技术与开发"));

    // 4. CliBridgeProvider stays strictly feature-gated (disabled by default)
    let cli_ctx = ProviderCallContext {
        config: make_provider_config(PROVIDER_ID_CLI, ProviderKind::CliBridge, None, "local-cli"),
        api_key: None,
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    };
    let cli_err = CliBridgeProvider::new()
        .organize(&cli_ctx, &make_input("local-cli", false))
        .await
        .expect_err("cli_bridge organize must be gated off by default");
    assert_eq!(cli_err.code, ErrorCode::FeatureDisabled);
}

// =============================================================================
// 3. ClipboardBridge organize & End-to-End Mock Organize + Batch + Undo
// =============================================================================

#[tokio::test]
async fn end_to_end_mock_organize_protects_raw_content_supports_batch_cancel_and_undo() {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState");
    state.with_db(db::init_database).expect("init_database");

    let raw_content = "原封不动保留的用户灵感原文：研究 Rust + SQLite FTS5 trigram 中文检索与背压设计。";
    let raw_url = "https://docs.rs/rusqlite/latest/rusqlite/";

    // Item 1: Has manual title, content, source_url, and initial tag
    let item_titled = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Note),
                    title: Some("我手写的标题".to_string()),
                    content: Some(raw_content.to_string()),
                    source_url: Some(raw_url.to_string()),
                    tags: Some(vec!["原始标签".to_string()]),
                    status: Some(KnowledgeItemStatus::Inbox),
                    ..Default::default()
                },
            )
        })
        .expect("create item_titled");

    // Item 2: Empty title (AI should generate a title)
    let item_untitled = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Prompt),
                    title: Some(String::new()),
                    content: Some("Midjourney v6.1 cinematic golden hour architecture prompt".to_string()),
                    status: Some(KnowledgeItemStatus::Inbox),
                    ..Default::default()
                },
            )
        })
        .expect("create item_untitled");

    // 1. Single-item Mock organize on titled item (default overwrite_title = None/false)
    let single_outcome = execute_organize_item(
        None,
        &state,
        OrganizeKnowledgeRequest {
            request_id: Some("org-single-1".to_string()),
            item_id: item_titled.id.clone(),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            instruction: None,
            overwrite_title: None,
        },
    )
    .await
    .expect("execute_organize_item");

    assert_eq!(single_outcome.item.status, KnowledgeItemStatus::Organized);
    assert!(single_outcome.item.has_undo_snapshot);
    assert!(single_outcome.item.pre_organize_snapshot.is_some());
    // Content & source_url MUST remain untouched; manual title MUST be preserved by default
    assert_eq!(single_outcome.item.content, raw_content);
    assert_eq!(single_outcome.item.source_url.as_deref(), Some(raw_url));
    assert_eq!(single_outcome.item.title, "我手写的标题");
    assert!(!single_outcome.item.summary.is_empty());
    assert!(single_outcome.item.category_id.is_some());

    // 2. One-click undo restores ALL pre-organize fields & original tags
    let undone = execute_undo_organize(None, &state, &item_titled.id).expect("undo organize");
    assert_eq!(undone.status, KnowledgeItemStatus::Inbox);
    assert_eq!(undone.title, "我手写的标题");
    assert_eq!(undone.summary, "");
    assert!(undone.category_id.is_none());
    assert!(!undone.has_undo_snapshot);
    assert_eq!(
        undone.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        vec!["原始标签"]
    );

    // 3. Explicit title overwrite end-to-end (`overwrite_title: Some(true)`) + undo
    let overwritten_outcome = execute_organize_item(
        None,
        &state,
        OrganizeKnowledgeRequest {
            request_id: Some("org-overwrite-1".to_string()),
            item_id: item_titled.id.clone(),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            instruction: None,
            overwrite_title: Some(true),
        },
    )
    .await
    .expect("execute_organize_item with overwrite_title=true");
    assert_ne!(overwritten_outcome.item.title, "我手写的标题");
    assert_eq!(overwritten_outcome.item.content, raw_content);
    assert_eq!(overwritten_outcome.item.source_url.as_deref(), Some(raw_url));

    let restored_from_e2e =
        execute_undo_organize(None, &state, &item_titled.id).expect("undo e2e overwrite");
    assert_eq!(restored_from_e2e.title, "我手写的标题");

    // Also verify DB helper directly (`preserve_existing_title = false`) + undo
    let overwritten = state
        .with_db(|conn| {
            db::apply_knowledge_organize_result_with_options(
                conn,
                &state,
                &item_titled.id,
                &OrganizeResult {
                    title: "AI 覆盖后的新标题".to_string(),
                    summary: "显式开启覆盖标题后的摘要".to_string(),
                    category_name: "技术与开发".to_string(),
                    tags: vec!["Rust".to_string()],
                    suggested_kind: KnowledgeItemKind::Note,
                },
                false,
            )
        })
        .expect("apply with overwrite title");
    assert_eq!(overwritten.title, "AI 覆盖后的新标题");
    assert_eq!(overwritten.content, raw_content);
    let restored_again =
        execute_undo_organize(None, &state, &item_titled.id).expect("undo overwritten title");
    assert_eq!(restored_again.title, "我手写的标题");

    // 4. Batch organize with an invalid ID in the middle: isolates failure & finishes remaining items
    let batch_res = execute_batch_organize(
        None,
        &state,
        BatchOrganizeKnowledgeRequest {
            request_id: Some("batch-org-1".to_string()),
            item_ids: Some(vec![
                item_titled.id.clone(),
                "ki-does-not-exist".to_string(),
                item_untitled.id.clone(),
            ]),
            inbox_only: Some(false),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            instruction: None,
            overwrite_title: Some(false),
        },
    )
    .await
    .expect("execute_batch_organize");
    assert_eq!(batch_res.total_requested, 3);
    assert_eq!(batch_res.succeeded.len(), 2);
    assert_eq!(batch_res.failed.len(), 1);
    assert_eq!(batch_res.failed[0].item_id, "ki-does-not-exist");
    assert!(!batch_res.cancelled);

    // Untitled item should now have an AI-generated title
    let organized_untitled = state
        .with_db(|conn| db::get_knowledge_item(conn, &state, &item_untitled.id))
        .expect("get untitled item");
    assert!(!organized_untitled.title.trim().is_empty());
    assert_eq!(organized_untitled.status, KnowledgeItemStatus::Organized);

    // 5. Clipboard Bridge organize package + tolerant paste + error raw_output
    let clip_pkg = prepare_clipboard_organize(
        None,
        &state,
        &ClipboardOrganizePreparePayload {
            item_id: item_titled.id.clone(),
            instruction: Some("保持简洁".to_string()),
            copy_to_clipboard: Some(false),
        },
    )
    .expect("prepare_clipboard_organize");
    assert!(clip_pkg.prompt_text.contains("技术与开发"));
    assert!(clip_pkg.prompt_text.contains("保持简洁"));

    let bad_clip_err = parse_clipboard_organize(
        None,
        &state,
        &ClipboardOrganizeParsePayload {
            item_id: item_titled.id.clone(),
            raw_text: Some("这不是 JSON 回复原文".to_string()),
            provider_id: Some(PROVIDER_ID_CLIPBOARD.to_string()),
            overwrite_title: None,
        },
    )
    .expect_err("invalid clipboard organize reply must fail");
    assert_eq!(bad_clip_err.code, ErrorCode::ProviderResponseInvalid);
    assert_eq!(bad_clip_err.raw_output.as_deref(), Some("这不是 JSON 回复原文"));

    let clip_outcome = parse_clipboard_organize(
        None,
        &state,
        &ClipboardOrganizeParsePayload {
            item_id: item_titled.id.clone(),
            raw_text: Some(format!("```json\n{SAMPLE_ORGANIZE_JSON}\n```")),
            provider_id: Some(PROVIDER_ID_CLIPBOARD.to_string()),
            overwrite_title: Some(false),
        },
    )
    .expect("valid clipboard organize reply");
    assert_eq!(clip_outcome.item.title, "我手写的标题");
    assert_eq!(clip_outcome.item.category_name.as_deref(), Some("技术与开发"));
    assert_eq!(
        clip_outcome.item.organized_by.as_deref(),
        Some("剪贴板人工桥接 / manual-clipboard")
    );
    assert!(clip_outcome.item.organized_at.is_some());

    // 6. Cooperative cancellation token check on MockProvider::organize
    let cancelled_token = CancelToken::new();
    cancelled_token.cancel();
    let cancel_ctx = ProviderCallContext {
        config: make_provider_config(PROVIDER_ID_MOCK, ProviderKind::Mock, None, "mock-v1"),
        api_key: None,
        settings: AppSettings::default(),
        cancel: cancelled_token,
    };
    let cancel_err = MockProvider::new()
        .organize(
            &cancel_ctx,
            &ProviderOrganizeInput {
                request_id: "org-cancel".to_string(),
                item: item_titled,
                existing_categories: sample_categories(),
                existing_tags: vec![],
                model: "mock-v1".to_string(),
                instruction: None,
                overwrite_title: false,
                image_assets: vec![],
            },
        )
        .await
        .expect_err("cancelled mock organize must return Cancelled");
    assert_eq!(cancel_err.code, ErrorCode::Cancelled);
}
