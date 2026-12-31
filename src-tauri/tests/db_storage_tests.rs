//! Integration tests for SQLite migrations, seeding, project/prompt/version CRUD,
//! immutable rollback, storage path-traversal & no-overwrite guards, and Markdown/JSON export.

use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    CreateProjectPayload, CreatePromptPayload, CreatePromptVersionPayload, ExportFormat,
    ExportPackage, ListProjectsQuery, ListPromptsQuery, MediaKind, ProjectCategory,
    ProjectLicense, ProjectVisibility, PromptModality, PromptSourceType, ProviderKind,
    ReverseResult, ReverseStructuredTags, ReverseTargetPresets, RollbackPromptVersionPayload,
    SaveReverseToProjectPayload, StyleBias, UpdateProjectPayload, UpdatePromptPayload,
    UpdateSettingsPayload, UpsertProviderPayload, DEFAULT_GEMINI_MODEL, PROVIDER_ID_CLI,
    PROVIDER_ID_GEMINI, PROVIDER_ID_MOCK,
};
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::storage;

fn setup_state() -> (tempfile::TempDir, AppState) {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("init_database should succeed");
    (dir, state)
}

fn make_png_bytes() -> Vec<u8> {
    let img = RgbaImage::from_pixel(16, 16, Rgba([20, 180, 140, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

#[test]
fn migrations_are_idempotent_and_seed_six_providers_and_starter_projects_once() {
    let (_dir, state) = setup_state();

    // Run init_database a second time to verify idempotency
    state
        .with_db(db::init_database)
        .expect("second init_database must be idempotent");

    let schema_ver = state
        .with_db(db::current_schema_version)
        .expect("schema version");
    assert_eq!(schema_ver, 7);

    // Verify v7 demo board was seeded once and does not resurrect after deletion
    let seeded_boards = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list seeded boards");
    assert_eq!(seeded_boards.len(), 1);
    let demo_board_id = seeded_boards[0].id.clone();
    state
        .with_db(|conn| db::delete_board(conn, &demo_board_id))
        .expect("delete demo board");
    state
        .with_db(db::init_database)
        .expect("re-running init_database after demo delete");
    let boards_after = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list boards after re-init");
    assert!(
        boards_after.is_empty(),
        "deleted demo board must never resurrect (custom_boards_seed_v7 guard)"
    );

    // Verify ui_mode, v5 updater, & v6 knowledge selection defaults and persistence cleanly
    let mut loaded_settings = state
        .with_db(db::get_app_settings)
        .expect("get_app_settings");
    assert_eq!(loaded_settings.ui_mode, origicue_desktop_lib::models::UiMode::Standard);
    assert!(loaded_settings.auto_check_updates);
    assert_eq!(loaded_settings.update_endpoint_url, None);
    assert_eq!(loaded_settings.skipped_update_version, None);
    assert_eq!(loaded_settings.last_update_check_at, None);
    assert!(loaded_settings.knowledge_ctrl_drag_select);
    assert!(loaded_settings.knowledge_shift_range_select);
    assert!(!loaded_settings.knowledge_quick_trash_visible);
    loaded_settings.ui_mode = origicue_desktop_lib::models::UiMode::Minimal;
    loaded_settings.knowledge_ctrl_drag_select = false;
    loaded_settings.knowledge_quick_trash_visible = true;
    let saved_settings = state
        .with_db(|conn| db::save_app_settings(conn, &loaded_settings))
        .expect("save_app_settings with minimal mode");
    assert_eq!(saved_settings.ui_mode, origicue_desktop_lib::models::UiMode::Minimal);
    assert!(!saved_settings.knowledge_ctrl_drag_select);
    assert!(saved_settings.knowledge_quick_trash_visible);
    let reloaded_settings = state
        .with_db(db::get_app_settings)
        .expect("reload app_settings");
    assert_eq!(reloaded_settings.ui_mode, origicue_desktop_lib::models::UiMode::Minimal);
    assert!(!reloaded_settings.knowledge_ctrl_drag_select);
    assert!(reloaded_settings.knowledge_quick_trash_visible);

    // Ensure provider_configs table has NO plaintext api_key column
    let columns: Vec<String> = state
        .with_db(|conn| {
            let mut stmt = conn.prepare("PRAGMA table_info(provider_configs)")?;
            let names = stmt
                .query_map([], |row| row.get::<_, String>(1))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(names)
        })
        .expect("pragma table_info");
    assert!(!columns.iter().any(|c| c.to_ascii_lowercase().contains("api_key")));

    // Verify 6 built-in providers
    let providers = state
        .with_db(db::list_provider_records)
        .expect("list_provider_records");
    assert_eq!(providers.len(), 6);
    assert!(providers.iter().all(|p| p.builtin));

    let gemini = providers
        .iter()
        .find(|p| p.id == PROVIDER_ID_GEMINI)
        .expect("builtin-gemini");
    assert_eq!(gemini.default_model, DEFAULT_GEMINI_MODEL);

    let cli = providers
        .iter()
        .find(|p| p.id == PROVIDER_ID_CLI)
        .expect("builtin-cli");
    assert!(!cli.enabled, "cli_bridge must be disabled by default");

    // Built-in providers cannot be deleted
    let del_builtin_err = state
        .with_db(|conn| db::delete_provider_record(conn, PROVIDER_ID_MOCK))
        .expect_err("deleting builtin provider must fail");
    assert_eq!(del_builtin_err.code, ErrorCode::ValidationError);

    // Custom provider can be created and deleted cleanly
    let custom = state
        .with_db(|conn| {
            db::upsert_provider_record(
                conn,
                &UpsertProviderPayload {
                    id: None,
                    name: "本地 Ollama 测试".to_string(),
                    kind: ProviderKind::OpenaiCompatible,
                    enabled: Some(true),
                    base_url: Some("http://127.0.0.1:11434/v1".to_string()),
                    default_model: "qwen2.5vl:7b".to_string(),
                    available_models: Some(vec!["qwen2.5vl:7b".to_string()]),
                    timeout_sec: Some(45),
                    cli_command: None,
                    cli_args_template: None,
                    extra_headers: None,
                },
            )
        })
        .expect("upsert custom provider");
    assert!(!custom.builtin);
    state
        .with_db(|conn| db::delete_provider_record(conn, &custom.id))
        .expect("delete custom provider");

    // Starter projects seeded on first launch
    let initial_projects = state
        .with_db(|conn| db::list_projects(conn, &state, None))
        .expect("list starter projects");
    assert!(initial_projects.len() >= 2);

    // Deleting starter projects and re-running init_database must NOT resurrect them
    for proj in &initial_projects {
        state
            .with_db(|conn| db::delete_project(conn, &proj.id))
            .expect("delete starter project");
    }
    state
        .with_db(db::init_database)
        .expect("re-init after deleting starters");
    let after_reinit = state
        .with_db(|conn| db::list_projects(conn, &state, None))
        .expect("list after re-init");
    assert!(after_reinit.is_empty());
}

#[test]
fn project_prompt_version_crud_and_non_destructive_rollback_work() {
    let (_dir, state) = setup_state();

    let created_project = state
        .with_db(|conn| {
            db::create_project(
                conn,
                &state,
                &CreateProjectPayload {
                    name: "赛博分镜实验室".to_string(),
                    slug: Some("cyber-storyboard-lab".to_string()),
                    description: Some("用于验证 CRUD 与版本回滚".to_string()),
                    readme: Some("# Lab README".to_string()),
                    cover_media_path: None,
                    category: Some(ProjectCategory::AiVideo),
                    tags: Some(vec!["赛博朋克".to_string(), "分镜".to_string()]),
                    visibility: Some(ProjectVisibility::Public),
                    is_open_source: Some(true),
                    license: Some(ProjectLicense::Mit),
                },
            )
        })
        .expect("create_project");
    assert_eq!(created_project.summary.slug, "cyber-storyboard-lab");

    // Duplicate explicit slug must conflict
    let dup_err = state
        .with_db(|conn| {
            db::create_project(
                conn,
                &state,
                &CreateProjectPayload {
                    name: "重复标识项目".to_string(),
                    slug: Some("cyber-storyboard-lab".to_string()),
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
        .expect_err("duplicate slug must conflict");
    assert_eq!(dup_err.code, ErrorCode::Conflict);

    // Update & filter projects
    let updated_project = state
        .with_db(|conn| {
            db::update_project(
                conn,
                &state,
                &created_project.summary.id,
                &UpdateProjectPayload {
                    description: Some("更新后的分镜项目说明".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("update_project");
    assert_eq!(updated_project.summary.description, "更新后的分镜项目说明");

    let filtered = state
        .with_db(|conn| {
            db::list_projects(
                conn,
                &state,
                Some(&ListProjectsQuery {
                    q: Some("赛博分镜".to_string()),
                    category: Some("AI_VIDEO".to_string()),
                    visibility: Some("PUBLIC".to_string()),
                    open_source_only: Some(true),
                }),
            )
        })
        .expect("filtered projects");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, created_project.summary.id);

    // Create prompt (v1)
    let prompt_v1 = state
        .with_db(|conn| {
            db::create_prompt(
                conn,
                &state,
                &CreatePromptPayload {
                    project_id: created_project.summary.id.clone(),
                    title: "霓虹走廊推镜".to_string(),
                    modality: Some(PromptModality::Video),
                    target_model: Some("Veo".to_string()),
                    tags: Some(vec!["运镜".to_string()]),
                    source_type: Some(PromptSourceType::Manual),
                    prompt_en: Some("v1 dolly shot through neon corridor".to_string()),
                    prompt_zh: Some("v1 霓虹走廊缓慢推轨镜头".to_string()),
                    negative_prompt: Some("jitter, blur".to_string()),
                    system_prompt: None,
                    structured_tags: None,
                    target_presets: None,
                    media_path: None,
                    thumbnail_path: None,
                    provider_id: None,
                    model_used: None,
                    changelog: Some("初始创建 v1".to_string()),
                },
            )
        })
        .expect("create_prompt");
    assert_eq!(prompt_v1.version_count, 1);

    // Update prompt metadata
    let prompt_renamed = state
        .with_db(|conn| {
            db::update_prompt(
                conn,
                &state,
                &prompt_v1.id,
                &UpdatePromptPayload {
                    title: Some("霓虹走廊推镜（修订）".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("update_prompt");
    assert_eq!(prompt_renamed.title, "霓虹走廊推镜（修订）");

    // Append v2
    let prompt_v2 = state
        .with_db(|conn| {
            db::create_prompt_version(
                conn,
                &state,
                &prompt_v1.id,
                &CreatePromptVersionPayload {
                    prompt_en: Some("v2 anamorphic dolly shot with rain mist".to_string()),
                    prompt_zh: Some("v2 变形宽银幕雨雾推轨镜头".to_string()),
                    changelog: Some("加入雨雾与变形宽银幕".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("create_prompt_version v2");
    assert_eq!(prompt_v2.version_count, 2);
    assert_eq!(prompt_v2.latest_version.as_ref().unwrap().version_number, 2);

    // Roll back to v1 -> MUST create v3 without deleting v1 or v2
    let prompt_v3 = state
        .with_db(|conn| {
            db::rollback_prompt_version(
                conn,
                &state,
                &prompt_v1.id,
                &RollbackPromptVersionPayload {
                    target_version_number: 1,
                    changelog: Some("回滚至 v1 基准".to_string()),
                },
            )
        })
        .expect("rollback_prompt_version");
    assert_eq!(prompt_v3.version_count, 3);
    assert_eq!(prompt_v3.versions.len(), 3);
    let latest = prompt_v3.latest_version.as_ref().unwrap();
    assert_eq!(latest.version_number, 3);
    assert_eq!(latest.prompt_en, "v1 dolly shot through neon corridor");
    assert_eq!(latest.changelog, "回滚至 v1 基准");
    // v2 still intact in history
    assert!(prompt_v3
        .versions
        .iter()
        .any(|v| v.version_number == 2 && v.prompt_en.contains("v2 anamorphic")));

    // Save reverse result -> creates new prompt v1, then appends v2
    let (media_rel, media_abs) =
        storage::save_bytes_to_media(&state, &make_png_bytes(), "png").expect("save media");
    let reverse_res = ReverseResult {
        request_id: "req-save-1".to_string(),
        title: "反推保存测试".to_string(),
        modality: MediaKind::Image,
        source_type: PromptSourceType::ReverseImage,
        target_model: "Midjourney v6.1".to_string(),
        style_bias: StyleBias::Photorealistic,
        prompt_en: "Editorial studio portrait with soft key light".to_string(),
        prompt_zh: "柔和主光影棚人像写实摄影".to_string(),
        negative_prompt: "blur, cartoon".to_string(),
        structured_tags: ReverseStructuredTags {
            material: Some("亚麻织物与哑光皮肤质感".to_string()),
            ..Default::default()
        },
        target_presets: ReverseTargetPresets {
            midjourney: Some("Editorial studio portrait --v 6.1".to_string()),
            ..Default::default()
        },
        tags: vec!["影棚".to_string(), "人像".to_string()],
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
        elapsed_ms: 12,
        notice: None,
    };

    let saved_v1 = state
        .with_db(|conn| {
            db::save_reverse_to_project(
                conn,
                &state,
                &SaveReverseToProjectPayload {
                    project_id: created_project.summary.id.clone(),
                    target_prompt_id: None,
                    title: None,
                    target_model: None,
                    tags: None,
                    changelog: Some("反推新建 v1".to_string()),
                    reverse_result: reverse_res.clone(),
                },
            )
        })
        .expect("save reverse as v1");
    assert_eq!(saved_v1.version_count, 1);

    let mut reverse_res_v2 = reverse_res;
    reverse_res_v2.prompt_en = "Editorial studio portrait with dramatic rim light".to_string();
    let saved_v2 = state
        .with_db(|conn| {
            db::save_reverse_to_project(
                conn,
                &state,
                &SaveReverseToProjectPayload {
                    project_id: created_project.summary.id.clone(),
                    target_prompt_id: Some(saved_v1.id.clone()),
                    title: None,
                    target_model: None,
                    tags: None,
                    changelog: Some("精修追加 v2".to_string()),
                    reverse_result: reverse_res_v2,
                },
            )
        })
        .expect("append reverse as v2");
    assert_eq!(saved_v2.id, saved_v1.id);
    assert_eq!(saved_v2.version_count, 2);

    // List prompts in project and delete prompt
    let prompts_in_proj = state
        .with_db(|conn| {
            db::list_prompts(
                conn,
                &state,
                &ListPromptsQuery {
                    project_id: Some(created_project.summary.id.clone()),
                    q: None,
                    modality: None,
                },
            )
        })
        .expect("list_prompts");
    assert_eq!(prompts_in_proj.len(), 2);

    state
        .with_db(|conn| db::delete_prompt(conn, &prompt_v1.id))
        .expect("delete_prompt");
    assert_eq!(
        state
            .with_db(|conn| db::get_prompt(conn, &state, &prompt_v1.id))
            .expect_err("deleted prompt must not be found")
            .code,
        ErrorCode::NotFound
    );
}

#[test]
fn storage_blocks_path_traversal_and_enforces_create_new_no_overwrite() {
    let (dir, state) = setup_state();

    for malicious in [
        "../origicue.db",
        "media/../../Windows/win.ini",
        r"media\..\origicue.db",
        r"C:\Windows\System32\cmd.exe",
        "/etc/passwd",
        "logs/app.log",
        "media/",
        "media/a\0b.png",
        "media/C:/escape.png",
    ] {
        let err = storage::resolve_media_path(&state, malicious)
            .expect_err(&format!("must reject unsafe path: {malicious}"));
        assert_eq!(err.code, ErrorCode::StorageError);
    }

    // Valid relative path resolves cleanly inside media_dir without \\?\ prefix
    let (rel, abs) =
        storage::save_bytes_to_media(&state, &make_png_bytes(), "png").expect("save_bytes_to_media");
    assert!(rel.starts_with("media/"));
    assert!(abs.exists());
    assert!(!abs.to_string_lossy().starts_with(r"\\?\"));
    let resolved = storage::resolve_media_path(&state, &rel).expect("resolve valid media path");
    assert_eq!(resolved, abs);

    // write_new_file_no_overwrite must NEVER overwrite existing files
    let target = dir.path().join("no_overwrite.txt");
    storage::write_new_file_no_overwrite(&target, b"original-content")
        .expect("first create_new write should succeed");
    let conflict = storage::write_new_file_no_overwrite(&target, b"overwritten-content")
        .expect_err("second write to existing path must conflict");
    assert_eq!(conflict.code, ErrorCode::Conflict);
    assert_eq!(
        std::fs::read(&target).expect("read original"),
        b"original-content"
    );
}

#[test]
fn export_project_markdown_and_json_bundles_relative_media_without_leaking_paths() {
    let (dir, state) = setup_state();

    // Save a local PNG into media/ and bind it as cover + prompt version media
    let (media_rel, media_abs) =
        storage::save_bytes_to_media(&state, &make_png_bytes(), "png").expect("save png");

    let proj = state
        .with_db(|conn| {
            db::create_project(
                conn,
                &state,
                &CreateProjectPayload {
                    name: "导出验证项目".to_string(),
                    slug: Some("export-verify-proj".to_string()),
                    description: Some("校验 Markdown 与 JSON 导出及相对媒体打包".to_string()),
                    readme: Some("## 使用说明\n离线可迁移导出包。".to_string()),
                    cover_media_path: Some(media_rel.clone()),
                    category: Some(ProjectCategory::AiArt),
                    tags: Some(vec!["导出".to_string(), "便携".to_string()]),
                    visibility: Some(ProjectVisibility::Private),
                    is_open_source: Some(false),
                    license: Some(ProjectLicense::CcBy4),
                },
            )
        })
        .expect("create project");

    state
        .with_db(|conn| {
            db::create_prompt(
                conn,
                &state,
                &CreatePromptPayload {
                    project_id: proj.summary.id.clone(),
                    title: "导出测试提示词".to_string(),
                    modality: Some(PromptModality::Image),
                    target_model: Some("Flux.1".to_string()),
                    tags: Some(vec!["写实".to_string()]),
                    source_type: Some(PromptSourceType::ReverseImage),
                    prompt_en: Some("Crisp architectural studio render".to_string()),
                    prompt_zh: Some("利落建筑影棚渲染图".to_string()),
                    negative_prompt: Some("blur, noise".to_string()),
                    system_prompt: None,
                    structured_tags: Some(ReverseStructuredTags {
                        material: Some("哑光铝与磨砂玻璃".to_string()),
                        ..Default::default()
                    }),
                    target_presets: None,
                    media_path: Some(media_rel.clone()),
                    thumbnail_path: Some(media_rel.clone()),
                    provider_id: Some(PROVIDER_ID_MOCK.to_string()),
                    model_used: Some("mock-v1".to_string()),
                    changelog: Some("v1 初始导出素材".to_string()),
                },
            )
        })
        .expect("create prompt");

    let (detail, bundles) = state
        .with_db(|conn| db::load_project_export_bundles(conn, &state, &proj.summary.id))
        .expect("load_project_export_bundles");

    let export_root = tempfile::tempdir().expect("export root");

    // 1. Export Markdown to directory
    let md_res = storage::export_project_package(
        &state,
        &detail,
        &bundles,
        ExportFormat::Markdown,
        Some(export_root.path().to_str().expect("utf8 path")),
    )
    .expect("export markdown");
    let md_written = Path::new(md_res.written_path.as_deref().expect("written_path"));
    assert!(md_written.is_file());
    let md_export_dir = md_written.parent().expect("export dir");
    assert!(md_export_dir.join("media").is_dir());
    assert!(md_res.content.contains("# 导出验证项目"));
    assert!(md_res.content.contains("哑光铝与磨砂玻璃"));
    // Must not leak local absolute data directory path
    let abs_dir_str = dir.path().to_string_lossy().to_string();
    assert!(!md_res.content.contains(&abs_dir_str));
    assert!(!md_res.content.contains(&media_abs.to_string_lossy().to_string()));

    // 2. Export JSON to directory
    let json_res = storage::export_project_package(
        &state,
        &detail,
        &bundles,
        ExportFormat::Json,
        Some(export_root.path().to_str().expect("utf8 path")),
    )
    .expect("export json");
    let json_written = Path::new(json_res.written_path.as_deref().expect("written_path"));
    assert!(json_written.is_file());
    let parsed_pkg: ExportPackage =
        serde_json::from_str(&json_res.content).expect("valid ExportPackage JSON");
    assert_eq!(parsed_pkg.schema_version, "1.0");
    assert_eq!(parsed_pkg.source, "OrigiCue-Desktop");
    assert_eq!(parsed_pkg.prompts.len(), 1);
    let exported_v1 = &parsed_pkg.prompts[0].versions[0];
    let bundled_rel = exported_v1.media_path.as_deref().expect("relative media");
    assert!(bundled_rel.starts_with("media/"));
    assert!(exported_v1.media_absolute_path.is_none());
    assert!(exported_v1.thumbnail_absolute_path.is_none());
    assert!(json_written.parent().unwrap().join(bundled_rel).is_file());

    // 3. Explicit file export refuses to overwrite existing file
    let explicit_file = export_root.path().join("single-export.json");
    storage::export_project_package(
        &state,
        &detail,
        &bundles,
        ExportFormat::Json,
        Some(explicit_file.to_str().expect("utf8")),
    )
    .expect("first explicit export");
    let overwrite_err = storage::export_project_package(
        &state,
        &detail,
        &bundles,
        ExportFormat::Json,
        Some(explicit_file.to_str().expect("utf8")),
    )
    .expect_err("second explicit export to same path must fail");
    assert_eq!(overwrite_err.code, ErrorCode::Conflict);

    // 4. Reject parent directory traversal in export output_path
    let traversal_err = storage::export_project_package(
        &state,
        &detail,
        &bundles,
        ExportFormat::Markdown,
        Some("../escape.md"),
    )
    .expect_err("traversal output_path must fail");
    assert_eq!(traversal_err.code, ErrorCode::StorageError);
}

#[test]
fn double_option_payloads_distinguish_omitted_vs_explicit_null_clear() {
    let omitted: UpdateSettingsPayload =
        serde_json::from_str(r#"{}"#).expect("omitted settings json");
    assert_eq!(omitted.ffmpeg_custom_path, None);
    assert_eq!(omitted.default_project_id, None);

    let cleared: UpdateSettingsPayload = serde_json::from_str(
        r#"{"ffmpegCustomPath": null, "defaultProjectId": null}"#,
    )
    .expect("null settings json");
    assert_eq!(cleared.ffmpeg_custom_path, Some(None));
    assert_eq!(cleared.default_project_id, Some(None));

    let project_clear: UpdateProjectPayload =
        serde_json::from_str(r#"{"coverMediaPath": null}"#).expect("null cover json");
    assert_eq!(project_clear.cover_media_path, Some(None));
}
