//! Integration tests for Custom Boards AI Generation (Schema + Series Map Draft):
//! - Fault-tolerant JSON parsing (code fences, trailing commas, dangling edge cleanup, unsafe URL filtering, secret redaction)
//! - `wiremock` HTTP tests for OpenAI-compatible, Gemini Interactions API (`POST /v1/interactions`, `x-goog-api-key`, `gemini-4-hydrogen`), and Anthropic adapters
//! - Clipboard Bridge `prepare_clipboard_board_ai` / `parse_clipboard_board_ai` roundtrip
//! - Mock end-to-end preview -> existing-item deduplication -> transactional `apply_generated_board_map`

use std::collections::HashMap;

use serde_json::{json, Value};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    AiGenerateBoardMapRequest, AiGenerateBoardSchemaRequest, AppSettings,
    ApplyGeneratedBoardMapPayload, BoardAiTargetKind, BoardFieldDef, BoardFieldType,
    BoardItem, BoardMapEdgeType, BoardTemplateId, ClipboardBoardAiParsePayload,
    ClipboardBoardAiPreparePayload, CreateBoardItemPayload, CreateBoardPayload,
    ListBoardItemsQuery, ProviderCapabilities, ProviderConfig, ProviderKind,
    DEFAULT_GEMINI_MODEL, PROVIDER_ID_ANTHROPIC, PROVIDER_ID_GEMINI, PROVIDER_ID_MOCK,
    PROVIDER_ID_OPENAI,
};
use origicue_desktop_lib::providers::anthropic::{AnthropicProvider, ANTHROPIC_API_VERSION};
use origicue_desktop_lib::providers::clipboard_bridge::{
    parse_clipboard_board_ai, prepare_clipboard_board_ai,
};
use origicue_desktop_lib::providers::gemini::{GeminiProvider, GEMINI_API_REVISION};
use origicue_desktop_lib::providers::openai_compatible::OpenAiCompatibleProvider;
use origicue_desktop_lib::providers::parser::{
    parse_board_map_output, parse_board_schema_output,
};
use origicue_desktop_lib::providers::traits::{
    ProviderBoardMapInput, ProviderBoardSchemaInput, ProviderCallContext, ReverseProvider,
};
use origicue_desktop_lib::providers::{
    execute_apply_generated_board_map, execute_generate_board_map, execute_generate_board_schema,
};
use origicue_desktop_lib::state::{AppState, CancelToken};

const FAKE_SECRET_KEY: &str = "sk-origicue-board-ai-super-secret-99887766";

const SAMPLE_SCHEMA_JSON: &str = r##"{
  "name": "手冲咖啡豆风味录",
  "description": "记录产地、处理法、烘焙度、冲煮次数与风味评分",
  "icon": "sparkles",
  "color": "#f59e0b",
  "defaultView": "cards",
  "fields": [
    {
      "id": "status",
      "name": "饮用状态",
      "fieldType": "select",
      "isPrimaryStatus": true,
      "showOnCard": true,
      "options": [
        { "value": "wishlist", "label": "想买", "color": "#f59e0b" },
        { "value": "drinking", "label": "在喝", "color": "#3b82f6" },
        { "value": "finished", "label": "喝完", "color": "#10b981" }
      ]
    },
    {
      "id": "brew_count",
      "name": "冲煮杯数",
      "fieldType": "counter",
      "isPrimaryCounter": true,
      "counterUnit": "杯",
      "showOnCard": true
    },
    {
      "id": "rating",
      "name": "风味评分",
      "fieldType": "rating",
      "ratingMax": 5,
      "showOnCard": true
    },
    {
      "id": "shop_url",
      "name": "购买链接",
      "fieldType": "url",
      "showOnCard": false
    }
  ],
  "sampleItems": [
    {
      "title": "埃塞俄比亚 耶加雪菲 日晒",
      "subtitle": "浅烘 · 柑橘茉莉花香",
      "fieldValues": {
        "status": "drinking",
        "brew_count": 4,
        "rating": 5,
        "shop_url": "https://coffee.example.com/yirgacheffe"
      },
      "tags": ["花香", "浅烘"]
    }
  ]
}"##;

const SAMPLE_MAP_JSON: &str = r##"{
  "name": "中土世界推荐观影路线",
  "description": "先看正传三部曲再补前传",
  "direction": "LR",
  "groups": [
    { "tempId": "grp-1", "label": "第一阶段：正传三部曲", "color": "#6366f1" }
  ],
  "items": [
    {
      "tempId": "item-1",
      "title": "指环王：护戒使者",
      "subtitle": "2001",
      "groupTempId": "grp-1",
      "orderIndex": 1
    },
    {
      "tempId": "item-2",
      "title": "指环王：双塔奇兵",
      "subtitle": "2002",
      "groupTempId": "grp-1",
      "orderIndex": 2
    }
  ],
  "notes": [
    {
      "tempId": "note-1",
      "label": "观影建议",
      "noteText": "推荐直接观看加长版。",
      "color": "#f59e0b",
      "groupTempId": "grp-1"
    }
  ],
  "edges": [
    {
      "sourceTempId": "item-1",
      "targetTempId": "item-2",
      "edgeType": "sequel",
      "label": "续集"
    }
  ]
}"##;

fn setup_state() -> (tempfile::TempDir, AppState) {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("init_database should succeed");
    (dir, state)
}

fn make_ctx(
    id: &str,
    kind: ProviderKind,
    base_url: String,
    default_model: &str,
    api_key: Option<&str>,
) -> ProviderCallContext {
    ProviderCallContext {
        config: ProviderConfig {
            id: id.to_string(),
            name: format!("Test {id}"),
            kind,
            builtin: id.starts_with("builtin-"),
            enabled: true,
            base_url: Some(base_url),
            default_model: default_model.to_string(),
            available_models: vec![default_model.to_string()],
            timeout_sec: 15,
            capabilities: ProviderCapabilities::for_kind(kind),
            has_api_key: api_key.is_some(),
            masked_api_key: None,
            cli_command: None,
            cli_args_template: None,
            extra_headers: None,
            updated_at: "2026-12-30T00:00:00Z".to_string(),
        },
        api_key: api_key.map(ToString::to_string),
        settings: AppSettings::default(),
        cancel: CancelToken::new(),
    }
}

#[test]
fn board_ai_parser_handles_fences_trailing_commas_dangling_edges_and_unsafe_urls() {
    // 1. Schema parsing with prose, ```json fence, trailing commas, and unsafe URLs
    let fenced_schema = r##"好的，为你设计了面板结构如下：
```json
{
  "name": "咖啡品鉴板",
  "description": "记录手冲咖啡豆",
  "fields": [
    { "id": "status", "name": "状态", "fieldType": "select", "isPrimaryStatus": true, "options": [{ "value": "done", "label": "喝完", "color": "#10b981", },], },
    { "id": "shop_url", "name": "链接", "fieldType": "url", },
  ],
  "sampleItems": [
    {
      "title": "安全链接豆",
      "fieldValues": { "status": "done", "shop_url": "https://beans.example.com/1", },
    },
    {
      "title": "危险链接豆",
      "fieldValues": { "status": "done", "shop_url": "javascript:alert(1)", },
    },
  ],
}
```
希望有帮助！"##;

    let parsed_schema =
        parse_board_schema_output(fenced_schema).expect("fenced schema with trailing commas");
    assert_eq!(parsed_schema.name, "咖啡品鉴板");
    assert_eq!(parsed_schema.fields.len(), 2);
    assert_eq!(parsed_schema.sample_items.len(), 2);
    assert_eq!(
        parsed_schema.sample_items[0].field_values.get("shop_url"),
        Some(&json!("https://beans.example.com/1"))
    );
    assert!(
        !parsed_schema.sample_items[1]
            .field_values
            .contains_key("shop_url"),
        "javascript: URL must be stripped from parsed sample item"
    );

    // 2. Map parsing cleans dangling edges & self-loops and matches existing item case-insensitively
    let existing = vec![BoardItem {
        id: "bitem-existing-1".to_string(),
        board_id: "board-1".to_string(),
        title: "The Matrix".to_string(),
        subtitle: String::new(),
        summary: String::new(),
        cover_media_path: None,
        cover_media_absolute_path: None,
        field_values: HashMap::new(),
        tags: Vec::new(),
        linked_knowledge_ids: Vec::new(),
        pinned: false,
        favorite: false,
        sort_order: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }];
    let fields = vec![BoardFieldDef {
        id: "ref_url".to_string(),
        name: "资料链接".to_string(),
        field_type: BoardFieldType::Url,
        options: Vec::new(),
        is_primary_status: false,
        is_primary_counter: false,
        counter_unit: None,
        counter_max: None,
        rating_max: None,
        placeholder: None,
        show_on_card: false,
        sort_order: 1,
    }];

    let noisy_map = r##"```json
    {
      "name": "黑客帝国导图",
      "direction": "TB",
      "groups": [{ "tempId": "g1", "label": "正传", }],
      "items": [
        {
          "tempId": "n1",
          "title": "  the   matrix ",
          "groupTempId": "g1",
          "fieldValues": { "ref_url": "file:///C:/evil.exe" }
        },
        {
          "tempId": "n2",
          "title": "The Matrix Reloaded",
          "groupTempId": "nonexistent-group",
          "fieldValues": { "ref_url": "https://matrix.example.com/2" }
        },
      ],
      "edges": [
        { "sourceTempId": "n1", "targetTempId": "n2", "edgeType": "sequel", "label": "续集" },
        { "sourceTempId": "n1", "targetTempId": "n1", "edgeType": "related", "label": "自环应被丢弃" },
        { "sourceTempId": "n1", "targetTempId": "ghost-node", "edgeType": "order", "label": "悬空边应被丢弃" },
      ],
    }
    ```"##;

    let draft = parse_board_map_output(noisy_map, &existing, &fields).expect("parse map draft");
    assert_eq!(draft.items.len(), 2);
    assert_eq!(
        draft.items[0].existing_item_id.as_deref(),
        Some("bitem-existing-1")
    );
    assert!(
        draft.items[0]
            .field_values
            .as_ref()
            .is_none_or(|m| !m.contains_key("ref_url")),
        "file: URL must be filtered"
    );
    assert_eq!(draft.items[1].group_temp_id, None);
    assert_eq!(draft.edges.len(), 1);
    assert_eq!(draft.edges[0].edge_type, BoardMapEdgeType::Sequel);

    // 3. Invalid JSON preserves raw_output and redaction removes API keys
    let invalid_raw = format!("模型出错了，未返回 JSON（携带测试密钥 {FAKE_SECRET_KEY}）");
    let err = parse_board_schema_output(&invalid_raw)
        .expect_err("non-json must fail")
        .with_redacted_secrets(&[FAKE_SECRET_KEY]);
    assert_eq!(err.code, ErrorCode::ProviderResponseInvalid);
    let preserved = err.raw_output.as_deref().unwrap_or("");
    assert!(!preserved.is_empty());
    assert!(
        !preserved.contains(FAKE_SECRET_KEY),
        "raw_output must never leak API keys after redaction"
    );
}

#[tokio::test]
async fn wiremock_openai_gemini_and_anthropic_board_ai_schema_and_map() {
    let (_dir, state) = setup_state();
    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "远端 AI 测试面板".to_string(),
                    description: None,
                    icon: None,
                    color: None,
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create test board");

    // --- 1. OpenAI-compatible ---
    let openai_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header(
            "authorization",
            format!("Bearer {FAKE_SECRET_KEY}").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": { "content": SAMPLE_SCHEMA_JSON }
            }]
        })))
        .up_to_n_times(1)
        .mount(&openai_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header(
            "authorization",
            format!("Bearer {FAKE_SECRET_KEY}").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{
                "message": { "content": SAMPLE_MAP_JSON }
            }]
        })))
        .up_to_n_times(1)
        .mount(&openai_server)
        .await;

    let openai = OpenAiCompatibleProvider;
    let openai_ctx = make_ctx(
        PROVIDER_ID_OPENAI,
        ProviderKind::OpenaiCompatible,
        format!("{}/v1", openai_server.uri()),
        "gpt-4o-mini",
        Some(FAKE_SECRET_KEY),
    );
    let oa_schema = openai
        .generate_board_schema(
            &openai_ctx,
            &ProviderBoardSchemaInput {
                request_id: "req-oa-schema".to_string(),
                prompt: "手冲咖啡豆记录".to_string(),
                model: "gpt-4o-mini".to_string(),
            },
        )
        .await
        .expect("openai generate_board_schema");
    assert_eq!(oa_schema.schema.name, "手冲咖啡豆风味录");

    let oa_map = openai
        .generate_board_map(
            &openai_ctx,
            &ProviderBoardMapInput {
                request_id: "req-oa-map".to_string(),
                board: board.clone(),
                existing_items: Vec::new(),
                prompt: "中土世界系列导图".to_string(),
                model: "gpt-4o-mini".to_string(),
            },
        )
        .await
        .expect("openai generate_board_map");
    assert_eq!(oa_map.draft.items.len(), 2);

    // --- 2. Gemini Interactions API (POST /v1/interactions, x-goog-api-key header, no ?key=, gemini-4-hydrogen) ---
    let gemini_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .and(header("x-goog-api-key", FAKE_SECRET_KEY))
        .and(header("api-revision", GEMINI_API_REVISION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "completed",
            "output_text": SAMPLE_SCHEMA_JSON
        })))
        .up_to_n_times(1)
        .mount(&gemini_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/interactions"))
        .and(header("x-goog-api-key", FAKE_SECRET_KEY))
        .and(header("api-revision", GEMINI_API_REVISION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "completed",
            "output_text": SAMPLE_MAP_JSON
        })))
        .up_to_n_times(1)
        .mount(&gemini_server)
        .await;

    let gemini = GeminiProvider::new();
    let gemini_ctx = make_ctx(
        PROVIDER_ID_GEMINI,
        ProviderKind::Gemini,
        gemini_server.uri(),
        DEFAULT_GEMINI_MODEL,
        Some(FAKE_SECRET_KEY),
    );
    let gem_schema = gemini
        .generate_board_schema(
            &gemini_ctx,
            &ProviderBoardSchemaInput {
                request_id: "req-gem-schema".to_string(),
                prompt: "手冲咖啡豆记录".to_string(),
                model: "gemini-2.5-flash".to_string(), // Deprecated model must be auto-upgraded to gemini-4-hydrogen
            },
        )
        .await
        .expect("gemini generate_board_schema");
    assert_eq!(gem_schema.model_used, DEFAULT_GEMINI_MODEL);
    assert_eq!(gem_schema.schema.name, "手冲咖啡豆风味录");

    let gem_map = gemini
        .generate_board_map(
            &gemini_ctx,
            &ProviderBoardMapInput {
                request_id: "req-gem-map".to_string(),
                board: board.clone(),
                existing_items: Vec::new(),
                prompt: "中土世界观影路线".to_string(),
                model: DEFAULT_GEMINI_MODEL.to_string(),
            },
        )
        .await
        .expect("gemini generate_board_map");
    assert_eq!(gem_map.draft.groups.len(), 1);

    // Assert zero ?key= leakage in Gemini URLs and body uses gemini-4-hydrogen
    let gem_reqs = gemini_server
        .received_requests()
        .await
        .expect("gemini received requests");
    assert_eq!(gem_reqs.len(), 2);
    for req in &gem_reqs {
        assert!(
            req.url.query().is_none(),
            "Gemini API key must NEVER appear in URL query params"
        );
        let body: Value = serde_json::from_slice(&req.body).expect("valid json body");
        assert_eq!(body["model"].as_str(), Some(DEFAULT_GEMINI_MODEL));
    }

    // --- 3. Anthropic Messages API ---
    let anthropic_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", FAKE_SECRET_KEY))
        .and(header("anthropic-version", ANTHROPIC_API_VERSION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [{ "type": "text", "text": SAMPLE_SCHEMA_JSON }]
        })))
        .up_to_n_times(1)
        .mount(&anthropic_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", FAKE_SECRET_KEY))
        .and(header("anthropic-version", ANTHROPIC_API_VERSION))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [{ "type": "text", "text": SAMPLE_MAP_JSON }]
        })))
        .up_to_n_times(1)
        .mount(&anthropic_server)
        .await;

    let anthropic = AnthropicProvider;
    let anthropic_ctx = make_ctx(
        PROVIDER_ID_ANTHROPIC,
        ProviderKind::Anthropic,
        anthropic_server.uri(),
        "claude-sonnet-4-20250514",
        Some(FAKE_SECRET_KEY),
    );
    let ant_schema = anthropic
        .generate_board_schema(
            &anthropic_ctx,
            &ProviderBoardSchemaInput {
                request_id: "req-ant-schema".to_string(),
                prompt: "手冲咖啡豆记录".to_string(),
                model: "claude-sonnet-4-20250514".to_string(),
            },
        )
        .await
        .expect("anthropic generate_board_schema");
    assert_eq!(ant_schema.schema.fields.len(), 4);

    let ant_map = anthropic
        .generate_board_map(
            &anthropic_ctx,
            &ProviderBoardMapInput {
                request_id: "req-ant-map".to_string(),
                board,
                existing_items: Vec::new(),
                prompt: "中土世界观影路线".to_string(),
                model: "claude-sonnet-4-20250514".to_string(),
            },
        )
        .await
        .expect("anthropic generate_board_map");
    assert_eq!(ant_map.draft.edges.len(), 1);
}

#[test]
fn clipboard_bridge_board_ai_schema_and_map_roundtrip() {
    let (_dir, state) = setup_state();
    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "剪贴板桥接测试面板".to_string(),
                    description: None,
                    icon: None,
                    color: None,
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create board");

    let existing_item = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "指环王：护戒使者".to_string(),
                    subtitle: None,
                    summary: None,
                    cover_media_path: None,
                    field_values: None,
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create existing item");

    // 1. Schema prepare + parse
    let schema_pkg = prepare_clipboard_board_ai(
        None,
        &state,
        &ClipboardBoardAiPreparePayload {
            target: BoardAiTargetKind::Schema,
            board_id: None,
            prompt: "记录手冲咖啡豆风味".to_string(),
            copy_to_clipboard: Some(false),
        },
    )
    .expect("prepare clipboard schema");
    assert_eq!(schema_pkg.target, BoardAiTargetKind::Schema);
    assert!(schema_pkg.prompt_text.contains("记录手冲咖啡豆风味"));

    let schema_parsed = parse_clipboard_board_ai(
        None,
        &state,
        &ClipboardBoardAiParsePayload {
            target: BoardAiTargetKind::Schema,
            board_id: None,
            raw_text: Some(format!("```json\n{SAMPLE_SCHEMA_JSON}\n```")),
        },
    )
    .expect("parse clipboard schema");
    assert_eq!(
        schema_parsed.schema.expect("schema present").name,
        "手冲咖啡豆风味录"
    );

    // 2. Map prepare (includes existing item titles) + parse (matches existing_item_id)
    let map_pkg = prepare_clipboard_board_ai(
        None,
        &state,
        &ClipboardBoardAiPreparePayload {
            target: BoardAiTargetKind::Map,
            board_id: Some(board.summary.id.clone()),
            prompt: "中土世界观影导图".to_string(),
            copy_to_clipboard: Some(false),
        },
    )
    .expect("prepare clipboard map");
    assert!(map_pkg.prompt_text.contains("指环王：护戒使者"));

    let map_parsed = parse_clipboard_board_ai(
        None,
        &state,
        &ClipboardBoardAiParsePayload {
            target: BoardAiTargetKind::Map,
            board_id: Some(board.summary.id.clone()),
            raw_text: Some(SAMPLE_MAP_JSON.to_string()),
        },
    )
    .expect("parse clipboard map");
    let draft = map_parsed.map_draft.expect("map_draft present");
    let matched = draft
        .items
        .iter()
        .find(|i| i.title == "指环王：护戒使者")
        .expect("lotr 1 in draft");
    assert_eq!(
        matched.existing_item_id.as_deref(),
        Some(existing_item.id.as_str())
    );
}

#[tokio::test]
async fn mock_end_to_end_generate_preview_dedup_and_transactional_apply() {
    let (_dir, state) = setup_state();

    // 1. Mock schema generation is pure preview (does NOT insert into custom_boards)
    let boards_before = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list_boards before")
        .len();
    let schema_outcome = execute_generate_board_schema(
        None,
        &state,
        AiGenerateBoardSchemaRequest {
            request_id: Some("mock-schema-1".to_string()),
            prompt: "记录喝过的手冲咖啡豆".to_string(),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
        },
    )
    .await
    .expect("mock generate board schema");
    assert!(!schema_outcome.schema.fields.is_empty());
    let boards_after = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list_boards after")
        .len();
    assert_eq!(
        boards_before, boards_after,
        "ai_generate_board_schema must return preview only without mutating SQLite"
    );

    // 2. Create fresh movies board + 1 pre-existing item that matches Mock's LOTR map output
    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "Mock 导图去重验收面板".to_string(),
                    description: None,
                    icon: None,
                    color: None,
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create board");

    let pre_existing = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "指环王：护戒使者".to_string(),
                    subtitle: Some("已有条目应被复用".to_string()),
                    summary: None,
                    cover_media_path: None,
                    field_values: None,
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create pre-existing LOTR 1");

    // 3. Mock generate map -> preview only, flags existing_item_id on matching title
    let map_outcome = execute_generate_board_map(
        None,
        &state,
        AiGenerateBoardMapRequest {
            request_id: Some("mock-map-1".to_string()),
            board_id: board.summary.id.clone(),
            prompt: "《指环王》与《霍比特人》中土世界完整观影导图".to_string(),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            include_existing_items: Some(true),
        },
    )
    .await
    .expect("mock generate board map");

    assert!(!map_outcome.draft.groups.is_empty());
    assert!(!map_outcome.draft.items.is_empty());
    assert!(!map_outcome.draft.edges.is_empty());
    let maps_before_apply = state
        .with_db(|conn| db::list_board_maps(conn, &board.summary.id))
        .expect("list maps before apply");
    assert!(
        maps_before_apply.is_empty(),
        "ai_generate_board_map must not persist before user confirmation"
    );

    let matched_lotr1 = map_outcome
        .draft
        .items
        .iter()
        .find(|n| n.title == "指环王：护戒使者")
        .expect("mock LOTR draft includes 指环王：护戒使者");
    assert_eq!(
        matched_lotr1.existing_item_id.as_deref(),
        Some(pre_existing.id.as_str())
    );

    // 4. Transactional apply creates map, groups, nodes, edges AND reuses pre_existing item without duplication
    let draft_item_count = map_outcome.draft.items.len();
    let applied_map = execute_apply_generated_board_map(
        None,
        &state,
        ApplyGeneratedBoardMapPayload {
            board_id: board.summary.id.clone(),
            target_map_id: None,
            draft: map_outcome.draft,
            replace_existing: Some(false),
        },
    )
    .expect("execute_apply_generated_board_map");

    assert!(applied_map.items_by_id.contains_key(&pre_existing.id));
    assert_eq!(
        applied_map.items_by_id[&pre_existing.id].subtitle,
        "已有条目应被复用"
    );

    let all_items = state
        .with_db(|conn| {
            db::list_board_items(
                conn,
                &state,
                &ListBoardItemsQuery {
                    board_id: board.summary.id.clone(),
                    ..Default::default()
                },
            )
        })
        .expect("list board items after apply");
    assert_eq!(
        all_items.items.len(),
        draft_item_count,
        "existing item must be reused rather than duplicated"
    );
    let lotr1_matches = all_items
        .items
        .iter()
        .filter(|i| i.title == "指环王：护戒使者")
        .count();
    assert_eq!(lotr1_matches, 1);
}
