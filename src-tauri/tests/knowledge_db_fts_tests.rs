//! Integration tests for Personal Knowledge Base V1 SQLite v1->v2 smooth upgrade,
//! FTS5 trigram + LIKE short-query search, category/tag management, bidirectional
//! reverse/project bridging, Markdown/JSON export, and external URL validation.

use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use rusqlite::{params, Connection};
use serde_json::Value;

use origicue_desktop_lib::commands::desktop::validate_external_http_url;
use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    CreateKnowledgeItemPayload, CreateProjectPayload, ExportFormat, KnowledgeCaptureSource,
    KnowledgeItemKind, KnowledgeItemStatus, KnowledgeQuery, MediaKind, PromptSourceType,
    ProviderKind, ReverseResult, ReverseStructuredTags, ReverseTargetPresets,
    SaveKnowledgeToProjectPayload, SaveReverseToKnowledgePayload, StyleBias, ThemeMode,
    UpsertKnowledgeCategoryPayload, PROVIDER_ID_MOCK,
};
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::storage;

fn setup_v2_state() -> (tempfile::TempDir, AppState) {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("init_database v2");
    (dir, state)
}

fn make_png_bytes() -> Vec<u8> {
    let img = RgbaImage::from_pixel(16, 16, Rgba([60, 140, 220, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

#[test]
fn smooth_upgrade_from_v1_schema_preserves_legacy_data_and_seeds_v2_defaults() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("origicue.db");
    let now = "2026-12-26T10:00:00Z";

    // 1. Construct an authentic v1 database BEFORE v2 knowledge base tables/columns exist
    {
        let conn = Connection::open(&db_path).expect("open raw v1 db");
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE schema_migrations (
                 version INTEGER PRIMARY KEY,
                 name TEXT NOT NULL,
                 applied_at TEXT NOT NULL
             );

             CREATE TABLE app_meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE app_settings (
                 id TEXT PRIMARY KEY CHECK (id = 'default'),
                 image_provider_id TEXT NOT NULL,
                 image_model TEXT NOT NULL,
                 video_provider_id TEXT NOT NULL,
                 video_model TEXT NOT NULL,
                 default_style_bias TEXT NOT NULL,
                 max_video_size_mb INTEGER NOT NULL,
                 max_video_duration_sec INTEGER NOT NULL,
                 video_keyframe_count INTEGER NOT NULL,
                 ffmpeg_custom_path TEXT,
                 minimize_to_tray_on_close INTEGER NOT NULL DEFAULT 1,
                 global_shortcut TEXT NOT NULL,
                 theme TEXT NOT NULL DEFAULT 'system',
                 default_project_id TEXT,
                 enable_experimental_cli_bridge INTEGER NOT NULL DEFAULT 0,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE provider_configs (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 builtin INTEGER NOT NULL DEFAULT 0,
                 enabled INTEGER NOT NULL DEFAULT 1,
                 base_url TEXT,
                 default_model TEXT NOT NULL,
                 available_models_json TEXT NOT NULL DEFAULT '[]',
                 timeout_sec INTEGER NOT NULL DEFAULT 60,
                 cli_command TEXT,
                 cli_args_template_json TEXT,
                 extra_headers_json TEXT,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE projects (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 slug TEXT NOT NULL UNIQUE,
                 description TEXT NOT NULL DEFAULT '',
                 readme TEXT NOT NULL DEFAULT '',
                 cover_media_path TEXT,
                 category TEXT NOT NULL DEFAULT 'GENERAL',
                 tags_json TEXT NOT NULL DEFAULT '[]',
                 visibility TEXT NOT NULL DEFAULT 'PRIVATE',
                 is_open_source INTEGER NOT NULL DEFAULT 0,
                 license TEXT NOT NULL DEFAULT 'All-Rights-Reserved',
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE prompts (
                 id TEXT PRIMARY KEY,
                 project_id TEXT NOT NULL,
                 title TEXT NOT NULL,
                 modality TEXT NOT NULL DEFAULT 'IMAGE',
                 target_model TEXT NOT NULL DEFAULT '',
                 tags_json TEXT NOT NULL DEFAULT '[]',
                 source_type TEXT NOT NULL DEFAULT 'MANUAL',
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
             );

             CREATE TABLE prompt_versions (
                 id TEXT PRIMARY KEY,
                 prompt_id TEXT NOT NULL,
                 version_number INTEGER NOT NULL,
                 prompt_en TEXT NOT NULL DEFAULT '',
                 prompt_zh TEXT NOT NULL DEFAULT '',
                 negative_prompt TEXT NOT NULL DEFAULT '',
                 system_prompt TEXT NOT NULL DEFAULT '',
                 structured_tags_json TEXT NOT NULL DEFAULT '{}',
                 target_presets_json TEXT,
                 media_path TEXT,
                 thumbnail_path TEXT,
                 provider_id TEXT,
                 model_used TEXT,
                 changelog TEXT NOT NULL DEFAULT '',
                 created_at TEXT NOT NULL,
                 UNIQUE(prompt_id, version_number),
                 FOREIGN KEY (prompt_id) REFERENCES prompts(id) ON DELETE CASCADE
             );

             CREATE TABLE media_assets (
                 id TEXT PRIMARY KEY,
                 media_kind TEXT NOT NULL,
                 relative_path TEXT NOT NULL UNIQUE,
                 thumbnail_relative_path TEXT,
                 original_filename TEXT NOT NULL,
                 mime_type TEXT NOT NULL,
                 size_bytes INTEGER NOT NULL DEFAULT 0,
                 width INTEGER,
                 height INTEGER,
                 duration_sec REAL,
                 ffmpeg_used INTEGER NOT NULL DEFAULT 0,
                 created_at TEXT NOT NULL
             );",
        )
        .expect("create v1 schema");

        conn.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '0001_initial_schema', ?1)",
            params![now],
        )
        .expect("insert v1 migration");

        conn.execute(
            "INSERT INTO app_meta (key, value, updated_at) VALUES ('initial_seed_v1', '1', ?1)",
            params![now],
        )
        .expect("insert seed flag");

        conn.execute(
            "INSERT INTO app_settings (
                id, image_provider_id, image_model, video_provider_id, video_model,
                default_style_bias, max_video_size_mb, max_video_duration_sec,
                video_keyframe_count, ffmpeg_custom_path, minimize_to_tray_on_close,
                global_shortcut, theme, default_project_id, enable_experimental_cli_bridge, updated_at
             ) VALUES ('default', 'builtin-mock', 'mock-v1', 'builtin-mock', 'mock-v1',
                'CINEMATIC', 180, 120, 6, NULL, 1, 'Ctrl+Alt+K', 'dark', 'legacy-proj-1', 0, ?1)",
            params![now],
        )
        .expect("insert v1 settings");

        conn.execute(
            "INSERT INTO projects (
                id, name, slug, description, readme, category, tags_json,
                visibility, is_open_source, license, created_at, updated_at
             ) VALUES ('legacy-proj-1', '旧版保留项目', 'legacy-proj', 'v1 存量项目', '# Legacy', 'AI_ART', '[\"v1\"]',
                'PRIVATE', 0, 'MIT', ?1, ?1)",
            params![now],
        )
        .expect("insert v1 project");

        conn.execute(
            "INSERT INTO prompts (
                id, project_id, title, modality, target_model, tags_json, source_type, created_at, updated_at
             ) VALUES ('legacy-prompt-1', 'legacy-proj-1', '旧版提示词', 'IMAGE', 'Flux.1', '[\"胶片\"]', 'MANUAL', ?1, ?1)",
            params![now],
        )
        .expect("insert v1 prompt");

        conn.execute(
            "INSERT INTO prompt_versions (
                id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
                structured_tags_json, changelog, created_at
             ) VALUES ('legacy-pv-1', 'legacy-prompt-1', 1, 'legacy prompt v1', '旧版提示词 v1', '', '', '{}', 'v1 init', ?1)",
            params![now],
        )
        .expect("insert v1 version 1");

        conn.execute(
            "INSERT INTO prompt_versions (
                id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
                structured_tags_json, changelog, created_at
             ) VALUES ('legacy-pv-2', 'legacy-prompt-1', 2, 'legacy prompt v2', '旧版提示词 v2', '', '', '{}', 'v2 refine', ?1)",
            params![now],
        )
        .expect("insert v1 version 2");
    }

    // 2. Open with AppState and run init_database -> upgrades v1 -> v2 seamlessly
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("upgrade v1 -> v2 must succeed");

    // 3. Assert schema version == 7 and all legacy records remain 100% intact
    assert_eq!(
        state
            .with_db(db::current_schema_version)
            .expect("schema version"),
        7
    );

    let settings = state
        .with_db(db::get_app_settings)
        .expect("get_app_settings");
    assert_eq!(settings.global_shortcut, "Ctrl+Alt+K");
    assert_eq!(settings.theme, ThemeMode::Dark);
    assert_eq!(settings.default_project_id.as_deref(), Some("legacy-proj-1"));
    // Verify 3 new v2 columns received expected defaults
    assert_eq!(settings.default_organize_provider_id, PROVIDER_ID_MOCK);
    assert_eq!(settings.default_organize_model, "mock-v1");
    assert!(!settings.dropzone_enabled);
    // Verify 4 new v5 updater columns received expected defaults
    assert!(settings.auto_check_updates);
    assert_eq!(settings.update_endpoint_url, None);
    assert_eq!(settings.skipped_update_version, None);
    assert_eq!(settings.last_update_check_at, None);
    // Verify 3 new v6 knowledge selection columns received expected defaults
    assert!(settings.knowledge_ctrl_drag_select);
    assert!(settings.knowledge_shift_range_select);
    assert!(!settings.knowledge_quick_trash_visible);

    let legacy_proj = state
        .with_db(|conn| db::get_project(conn, &state, "legacy-proj-1"))
        .expect("legacy project must survive upgrade");
    assert_eq!(legacy_proj.summary.name, "旧版保留项目");

    let legacy_prompt = state
        .with_db(|conn| db::get_prompt(conn, &state, "legacy-prompt-1"))
        .expect("legacy prompt must survive upgrade");
    assert_eq!(legacy_prompt.version_count, 2);
    assert_eq!(
        legacy_prompt.latest_version.as_ref().unwrap().prompt_en,
        "legacy prompt v2"
    );

    // 4. Verify 7 starter knowledge categories seeded
    let categories = state
        .with_db(db::list_knowledge_categories)
        .expect("list categories");
    assert_eq!(categories.len(), 7);
    let cat_names: Vec<&str> = categories.iter().map(|c| c.name.as_str()).collect();
    for expected in [
        "产品与点子",
        "技术与开发",
        "视觉与设计",
        "AI 提示词",
        "文章与工具",
        "学习摘录",
        "随想待办",
    ] {
        assert!(cat_names.contains(&expected), "missing category {expected}");
    }

    // 5. Running init_database again must be strictly idempotent
    state
        .with_db(db::init_database)
        .expect("re-running init_database must be idempotent");
    assert_eq!(
        state
            .with_db(db::list_knowledge_categories)
            .expect("categories after re-init")
            .len(),
        7
    );
}

#[test]
fn category_deletion_uncategorizes_items_and_tag_mutations_sync_fts5() {
    let (_dir, state) = setup_v2_state();

    // Create custom category and bind an item to it
    let custom_cat = state
        .with_db(|conn| {
            db::upsert_knowledge_category(
                conn,
                &UpsertKnowledgeCategoryPayload {
                    id: None,
                    name: "临时实验分类".to_string(),
                    icon: Some("flask".to_string()),
                    color: Some("#10b981".to_string()),
                    sort: Some(99),
                },
            )
        })
        .expect("create custom category");

    let item = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Note),
                    title: Some("分类与标签同步验证".to_string()),
                    content: Some("用于验证删除分类不删条目及标签 FTS5 同步。".to_string()),
                    category_id: Some(custom_cat.id.clone()),
                    tags: Some(vec!["旧标签Alpha".to_string(), "待合并Beta".to_string()]),
                    ..Default::default()
                },
            )
        })
        .expect("create knowledge item");
    assert_eq!(item.category_id.as_deref(), Some(custom_cat.id.as_str()));

    // Delete category -> item survives with category_id = None
    state
        .with_db(|conn| db::delete_knowledge_category(conn, &custom_cat.id))
        .expect("delete custom category");
    let after_cat_del = state
        .with_db(|conn| db::get_knowledge_item(conn, &state, &item.id))
        .expect("item must survive category deletion");
    assert!(after_cat_del.category_id.is_none());

    // Rename tag -> searchable via FTS5 under the new tag name
    let alpha_tag = after_cat_del
        .tags
        .iter()
        .find(|t| t.name == "旧标签Alpha")
        .expect("alpha tag");
    let beta_tag = after_cat_del
        .tags
        .iter()
        .find(|t| t.name == "待合并Beta")
        .expect("beta tag");

    let (renamed_tag, affected) = state
        .with_db(|conn| db::rename_knowledge_tag(conn, &alpha_tag.id, "新标签Gamma"))
        .expect("rename tag");
    assert_eq!(renamed_tag.name, "新标签Gamma");
    assert_eq!(affected, vec![item.id.clone()]);

    let search_new_tag = state
        .with_db(|conn| {
            db::list_knowledge_items(
                conn,
                &state,
                &KnowledgeQuery {
                    search: Some("新标签Gamma".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("search renamed tag");
    assert_eq!(search_new_tag.items.len(), 1);
    assert_eq!(search_new_tag.items[0].id, item.id);

    // Merge beta_tag into renamed_tag -> beta_tag deleted, no duplicate on item
    let (merged_target, _) = state
        .with_db(|conn| db::merge_knowledge_tags(conn, &beta_tag.id, &renamed_tag.id))
        .expect("merge tags");
    assert_eq!(merged_target.id, renamed_tag.id);
    let after_merge = state
        .with_db(|conn| db::get_knowledge_item(conn, &state, &item.id))
        .expect("item after merge");
    assert_eq!(after_merge.tags.len(), 1);
    assert_eq!(after_merge.tags[0].name, "新标签Gamma");

    // Delete remaining tag -> removed from item and FTS5 index no longer matches it
    state
        .with_db(|conn| db::delete_knowledge_tag(conn, &renamed_tag.id))
        .expect("delete tag");
    let search_deleted_tag = state
        .with_db(|conn| {
            db::list_knowledge_items(
                conn,
                &state,
                &KnowledgeQuery {
                    search: Some("新标签Gamma".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("search deleted tag");
    assert!(search_deleted_tag.items.is_empty());
}

#[test]
fn fts5_trigram_and_short_query_like_fallback_search_across_all_fields() {
    let (_dir, state) = setup_v2_state();

    let item_zh = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Link),
                    title: Some("电影感光线与胶片构图笔记".to_string()),
                    content: Some("在夜间街头捕捉潮湿反光与橘猫剪影的拍摄心得，成功率 100%_测试。".to_string()),
                    summary: Some("提炼胶片质感与暗部宽容度的布光规律".to_string()),
                    source_url: Some("https://cine-notes.example.org/lighting-guide".to_string()),
                    tags: Some(vec!["摄影构图".to_string(), "AI".to_string()]),
                    ..Default::default()
                },
            )
        })
        .expect("create item_zh");

    let item_en = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Note),
                    title: Some("Rustls zero-copy streaming architecture".to_string()),
                    content: Some("Cyberpunk neon shader pipeline benchmarks and memory notes.".to_string()),
                    summary: Some("Low-overhead async TLS transport reference".to_string()),
                    tags: Some(vec!["rustls-tls".to_string()]),
                    ..Default::default()
                },
            )
        })
        .expect("create item_en");

    let run_search = |q: &str| -> Vec<String> {
        state
            .with_db(|conn| {
                db::list_knowledge_items(
                    conn,
                    &state,
                    &KnowledgeQuery {
                        search: Some(q.to_string()),
                        ..Default::default()
                    },
                )
            })
            .expect("search query")
            .items
            .into_iter()
            .map(|i| i.id)
            .collect()
    };

    // >=3 char Chinese (FTS5 trigram) across title, summary, tags, source_url
    assert_eq!(run_search("电影感光线"), vec![item_zh.id.clone()]);
    assert_eq!(run_search("暗部宽容度"), vec![item_zh.id.clone()]);
    assert_eq!(run_search("摄影构图"), vec![item_zh.id.clone()]);
    assert_eq!(run_search("lighting-guide"), vec![item_zh.id.clone()]);

    // >=3 char English (FTS5 trigram)
    assert_eq!(run_search("cyberpunk"), vec![item_en.id.clone()]);
    assert_eq!(run_search("rustls"), vec![item_en.id.clone()]);

    // 1–2 char Chinese & short English (auto fallback to escaped LIKE)
    assert_eq!(run_search("猫"), vec![item_zh.id.clone()]);
    assert_eq!(run_search("构图"), vec![item_zh.id.clone()]);
    assert_eq!(run_search("AI"), vec![item_zh.id.clone()]);

    // LIKE wildcard characters `%` and `_` must be escaped properly (no wildcard over-matching)
    assert_eq!(run_search("100%_"), vec![item_zh.id.clone()]);
    assert!(run_search("100%X").is_empty());
}

#[test]
fn reverse_project_bridging_and_knowledge_export_work_safely() {
    let (dir, state) = setup_v2_state();
    let (media_rel, media_abs) =
        storage::save_bytes_to_media(&state, &make_png_bytes(), "png").expect("save media");

    // 1. save_reverse_to_knowledge
    let rev = ReverseResult {
        request_id: "req-kb-1".to_string(),
        title: "赛博霓虹建筑静帧".to_string(),
        modality: MediaKind::Image,
        source_type: PromptSourceType::ReverseImage,
        target_model: "Midjourney v6.1".to_string(),
        style_bias: StyleBias::Cinematic,
        prompt_en: "Anamorphic neon architecture in rain, 35mm film grain".to_string(),
        prompt_zh: "雨夜变形宽银幕霓虹建筑静帧，35mm 胶片颗粒".to_string(),
        negative_prompt: "blurry, watermark".to_string(),
        structured_tags: ReverseStructuredTags::default(),
        target_presets: ReverseTargetPresets {
            midjourney: Some("Anamorphic neon architecture --v 6.1".to_string()),
            ..Default::default()
        },
        tags: vec!["赛博建筑".to_string(), "电影静帧".to_string()],
        media_path: media_rel.clone(),
        media_absolute_path: media_abs.to_string_lossy().to_string(),
        thumbnail_path: Some(media_rel.clone()),
        thumbnail_absolute_path: Some(media_abs.to_string_lossy().to_string()),
        keyframe_paths: vec![],
        duration_sec: None,
        width: Some(16),
        height: Some(16),
        provider_id: PROVIDER_ID_MOCK.to_string(),
        provider_kind: ProviderKind::Mock,
        model_used: "mock-v1".to_string(),
        elapsed_ms: 15,
        notice: None,
    };

    let saved_kb = state
        .with_db(|conn| {
            db::save_reverse_to_knowledge(
                conn,
                &state,
                &SaveReverseToKnowledgePayload {
                    reverse_result: rev,
                    title: None,
                    category_id: None,
                    tags: None,
                    status: Some(KnowledgeItemStatus::Inbox),
                },
            )
        })
        .expect("save_reverse_to_knowledge");
    assert_eq!(saved_kb.kind, KnowledgeItemKind::Prompt);
    assert_eq!(saved_kb.captured_via, KnowledgeCaptureSource::ReverseResult);
    assert_eq!(saved_kb.category_name.as_deref(), Some("AI 提示词"));
    assert_eq!(saved_kb.media.len(), 1);

    // 2. save_knowledge_to_project (create v1, then append v2)
    let proj = state
        .with_db(|conn| {
            db::create_project(
                conn,
                &state,
                &CreateProjectPayload {
                    name: "知识库转存项目".to_string(),
                    slug: Some("kb-bridge-proj".to_string()),
                    description: None,
                    readme: None,
                    cover_media_path: None,
                    category: None,
                    tags: None,
                    visibility: None,
                    is_open_source: None,
                    license: None,
                },
            )
        })
        .expect("create project");

    let prompt_v1 = state
        .with_db(|conn| {
            db::save_knowledge_to_project(
                conn,
                &state,
                &SaveKnowledgeToProjectPayload {
                    item_id: saved_kb.id.clone(),
                    project_id: proj.summary.id.clone(),
                    target_prompt_id: None,
                    title: None,
                    modality: None,
                    target_model: Some("Midjourney v6.1".to_string()),
                    tags: None,
                    changelog: Some("从知识库转存 v1".to_string()),
                },
            )
        })
        .expect("save_knowledge_to_project v1");
    assert_eq!(prompt_v1.version_count, 1);
    assert!(prompt_v1
        .latest_version
        .as_ref()
        .unwrap()
        .prompt_en
        .contains("Anamorphic neon architecture"));

    let prompt_v2 = state
        .with_db(|conn| {
            db::save_knowledge_to_project(
                conn,
                &state,
                &SaveKnowledgeToProjectPayload {
                    item_id: saved_kb.id.clone(),
                    project_id: proj.summary.id.clone(),
                    target_prompt_id: Some(prompt_v1.id.clone()),
                    title: None,
                    modality: None,
                    target_model: None,
                    tags: None,
                    changelog: Some("从知识库追加 v2".to_string()),
                },
            )
        })
        .expect("save_knowledge_to_project v2");
    assert_eq!(prompt_v2.id, prompt_v1.id);
    assert_eq!(prompt_v2.version_count, 2);

    // 3. Export knowledge base (Markdown & JSON) with relative media bundling & no overwrite
    let export_dir = tempfile::tempdir().expect("export dir");
    let categories = state
        .with_db(db::list_knowledge_categories)
        .expect("list categories");
    let listed = state
        .with_db(|conn| db::list_knowledge_items(conn, &state, &KnowledgeQuery::default()))
        .expect("list items");

    let md_res = storage::export_knowledge_package(
        &state,
        &listed.items,
        &categories,
        ExportFormat::Markdown,
        Some(export_dir.path().to_str().expect("utf8")),
    )
    .expect("export knowledge markdown");
    let md_path = Path::new(md_res.written_path.as_deref().expect("md written_path"));
    assert!(md_path.is_file());
    assert!(md_path.parent().unwrap().join("media").is_dir());
    assert!(md_res.content.contains("赛博霓虹建筑静帧"));
    assert!(!md_res
        .content
        .contains(&dir.path().to_string_lossy().to_string()));
    assert!(!md_res
        .content
        .contains(&media_abs.to_string_lossy().to_string()));

    let json_res = storage::export_knowledge_package(
        &state,
        &listed.items,
        &categories,
        ExportFormat::Json,
        Some(export_dir.path().to_str().expect("utf8")),
    )
    .expect("export knowledge json");
    let json_path = Path::new(json_res.written_path.as_deref().expect("json written_path"));
    assert!(json_path.is_file());
    let parsed: Value = serde_json::from_str(&json_res.content).expect("parse export json");
    assert_eq!(parsed["schemaVersion"], "1.0");
    assert_eq!(parsed["source"], "OrigiCue-Desktop");
    let rel_media = parsed["items"][0]["media"][0]["mediaPath"]
        .as_str()
        .expect("mediaPath");
    assert!(rel_media.starts_with("media/"));
    assert!(json_path.parent().unwrap().join(rel_media).is_file());
    assert!(!json_res.content.contains("apiKey"));

    // Explicit file export refuses to overwrite existing file
    let explicit_file = export_dir.path().join("kb-snapshot.json");
    storage::export_knowledge_package(
        &state,
        &listed.items,
        &categories,
        ExportFormat::Json,
        Some(explicit_file.to_str().expect("utf8")),
    )
    .expect("first explicit export");
    let conflict_err = storage::export_knowledge_package(
        &state,
        &listed.items,
        &categories,
        ExportFormat::Json,
        Some(explicit_file.to_str().expect("utf8")),
    )
    .expect_err("second export to same file must conflict");
    assert_eq!(conflict_err.code, ErrorCode::Conflict);
}

#[test]
fn external_url_validation_allows_http_https_and_blocks_dangerous_schemes() {
    assert!(validate_external_http_url("https://example.com/path?a=1#top").is_ok());
    assert!(validate_external_http_url("http://docs.origicue.org/guide").is_ok());

    for dangerous in [
        "",
        "   ",
        "file:///C:/Windows/win.ini",
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "ftp://files.example.com/a.zip",
        "https://example.com/\ncalc.exe",
        "cmd /C calc.exe",
    ] {
        let err = validate_external_http_url(dangerous)
            .expect_err(&format!("must reject dangerous external url: {dangerous}"));
        assert_eq!(err.code, ErrorCode::ValidationError);
    }
}

#[test]
fn uncategorized_filter_audit_fields_and_media_kind_protection_work() {
    let (_dir, state) = setup_v2_state();
    let (png_rel, _) = storage::save_bytes_to_media(&state, &make_png_bytes(), "png")
        .expect("save png");

    // 1. Create an uncategorized link item -> source_domain extracted & persisted
    let uncat_item = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    title: Some("未分类链接".to_string()),
                    source_url: Some("https://www.rust-lang.org/learn".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("create uncat item");
    assert_eq!(uncat_item.source_domain.as_deref(), Some("rust-lang.org"));
    assert!(uncat_item.organized_by.is_none());
    assert!(uncat_item.organized_at.is_none());

    // 2. Both "UNCAT" and "uncategorized" filters must match uncategorized items
    for alias in ["UNCAT", "uncategorized"] {
        let listed = state
            .with_db(|conn| {
                db::list_knowledge_items(
                    conn,
                    &state,
                    &KnowledgeQuery {
                        category_id: Some(alias.to_string()),
                        ..Default::default()
                    },
                )
            })
            .expect("list uncategorized");
        assert_eq!(listed.total, 1, "alias {alias} must return uncategorized item");
        assert_eq!(listed.uncategorized_count, 1);
        assert_eq!(listed.items[0].id, uncat_item.id);
    }

    // 3. Create an image-backed item and verify AI organize cannot downgrade it to `note`,
    //    records organized_by/organized_at, and undo restores them cleanly
    let img_item = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    kind: Some(KnowledgeItemKind::Image),
                    title: Some("视觉参考".to_string()),
                    media_paths: Some(vec![png_rel]),
                    ..Default::default()
                },
            )
        })
        .expect("create image item");

    let organized = state
        .with_db(|conn| {
            db::apply_knowledge_organize_result_with_meta(
                conn,
                &state,
                &img_item.id,
                &origicue_desktop_lib::models::OrganizeResult {
                    title: "AI 建议标题".to_string(),
                    summary: "视觉光影参考图".to_string(),
                    category_name: "视觉与设计".to_string(),
                    tags: vec!["光影".to_string()],
                    suggested_kind: KnowledgeItemKind::Note,
                },
                true,
                Some("内置 Mock / mock-v1"),
            )
        })
        .expect("apply organize with meta");
    assert_eq!(
        organized.kind,
        KnowledgeItemKind::Image,
        "media-backed item must not be downgraded to plain note"
    );
    assert_eq!(
        organized.organized_by.as_deref(),
        Some("内置 Mock / mock-v1")
    );
    assert!(organized.organized_at.is_some());

    let restored = state
        .with_db(|conn| db::undo_knowledge_organize(conn, &state, &img_item.id))
        .expect("undo organize");
    assert!(restored.organized_by.is_none());
    assert!(restored.organized_at.is_none());
}
