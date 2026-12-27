//! End-to-end zero-config Mock Provider smoke flow:
//! Import temporary PNG -> Mock reverse -> Iterative refinement -> Save v1 & v2 to project
//! -> Roll back to v1 (creating v3 without deleting history) -> Export Markdown & JSON and verify artifacts.

use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use origicue_desktop_lib::db;
use origicue_desktop_lib::media;
use origicue_desktop_lib::models::{
    CreateProjectPayload, ExportFormat, ExportPackage, ImportMediaFilePayload, MediaKind,
    ProjectCategory, ProjectLicense, ProjectVisibility, ProviderKind, RefineReverseRequest,
    ReverseRequest, RollbackPromptVersionPayload, SaveReverseToProjectPayload, StyleBias,
    PROVIDER_ID_MOCK,
};
use origicue_desktop_lib::providers;
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::storage;

#[tokio::test]
async fn zero_config_mock_e2e_import_reverse_refine_version_rollback_export() {
    let data_dir = tempfile::tempdir().expect("data dir");
    let source_dir = tempfile::tempdir().expect("source dir");
    let export_dir = tempfile::tempdir().expect("export dir");

    // 1. Initialize AppState & SQLite database (zero API keys configured)
    let state = AppState::new(data_dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("init_database");

    // 2. Create a valid temporary PNG image outside data_dir and import it
    let src_img_path = source_dir.path().join("golden_corridor.png");
    let img = RgbaImage::from_pixel(320, 180, Rgba([180, 140, 90, 255]));
    DynamicImage::ImageRgba8(img)
        .save_with_format(&src_img_path, ImageFormat::Png)
        .expect("write source png");

    let imported = media::import_media_file_internal(
        &state,
        &ImportMediaFilePayload {
            source_path: src_img_path.to_string_lossy().to_string(),
        },
    )
    .await
    .expect("import temporary png");
    assert_eq!(imported.media_kind, MediaKind::Image);
    assert_eq!(imported.width, Some(320));
    assert_eq!(imported.height, Some(180));

    state
        .with_db(|conn| db::record_media_asset(conn, &imported))
        .expect("record media asset");

    // 3. Run zero-config Mock reverse analysis
    let reverse_v1 = providers::execute_reverse(
        None,
        &state,
        ReverseRequest {
            request_id: Some("e2e-rev-1".to_string()),
            media_path: imported.relative_path.clone(),
            media_kind: MediaKind::Image,
            style_bias: StyleBias::Cinematic,
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            notes: Some("突出变形宽银幕光影纵深".to_string()),
            keyframe_paths: None,
            contact_sheet_path: None,
        },
    )
    .await
    .expect("mock reverse analysis");
    assert_eq!(reverse_v1.provider_kind, ProviderKind::Mock);
    assert!(reverse_v1.prompt_zh.contains("突出变形宽银幕光影纵深"));
    assert!(reverse_v1.structured_tags.material.is_some());
    assert!(reverse_v1.target_presets.midjourney.is_some());

    // 4. Run iterative refinement on top of v1 reverse result
    let refined_v2 = providers::execute_refine(
        None,
        &state,
        RefineReverseRequest {
            request_id: Some("e2e-ref-2".to_string()),
            previous_result: reverse_v1.clone(),
            instruction: "更强调 35mm 胶片颗粒与暖色逆光轮廓".to_string(),
            provider_id: Some(PROVIDER_ID_MOCK.to_string()),
            model: Some("mock-v1".to_string()),
            style_bias: Some(StyleBias::Cinematic),
        },
    )
    .await
    .expect("mock refine analysis");
    assert!(refined_v2.prompt_zh.contains("35mm 胶片颗粒"));
    assert!(refined_v2.tags.contains(&"精修迭代".to_string()));

    // 5. Create a target project and archive v1 & v2 into it
    let project = state
        .with_db(|conn| {
            db::create_project(
                conn,
                &state,
                &CreateProjectPayload {
                    name: "E2E 冒烟归档项目".to_string(),
                    slug: Some("e2e-smoke-project".to_string()),
                    description: Some("端到端 Mock 冒烟测试自动生成".to_string()),
                    readme: Some("# E2E Smoke\n验证导入 → 反推 → 精修 → 归档 → 回滚 → 导出".to_string()),
                    cover_media_path: Some(imported.relative_path.clone()),
                    category: Some(ProjectCategory::AiArt),
                    tags: Some(vec!["冒烟测试".to_string(), "影视静帧".to_string()]),
                    visibility: Some(ProjectVisibility::Private),
                    is_open_source: Some(false),
                    license: Some(ProjectLicense::Mit),
                },
            )
        })
        .expect("create e2e project");

    let saved_v1 = state
        .with_db(|conn| {
            db::save_reverse_to_project(
                conn,
                &state,
                &SaveReverseToProjectPayload {
                    project_id: project.summary.id.clone(),
                    target_prompt_id: None,
                    title: Some("黄昏长廊电影静帧".to_string()),
                    target_model: None,
                    tags: None,
                    changelog: Some("v1 Mock 首次反推归档".to_string()),
                    reverse_result: reverse_v1.clone(),
                },
            )
        })
        .expect("save v1");
    assert_eq!(saved_v1.version_count, 1);

    let saved_v2 = state
        .with_db(|conn| {
            db::save_reverse_to_project(
                conn,
                &state,
                &SaveReverseToProjectPayload {
                    project_id: project.summary.id.clone(),
                    target_prompt_id: Some(saved_v1.id.clone()),
                    title: None,
                    target_model: None,
                    tags: None,
                    changelog: Some("v2 精修版归档".to_string()),
                    reverse_result: refined_v2.clone(),
                },
            )
        })
        .expect("save v2");
    assert_eq!(saved_v2.version_count, 2);
    assert_eq!(saved_v2.latest_version.as_ref().unwrap().version_number, 2);

    // 6. Roll back to v1 -> produces v3 while retaining v1 & v2 history
    let rolled_back = state
        .with_db(|conn| {
            db::rollback_prompt_version(
                conn,
                &state,
                &saved_v1.id,
                &RollbackPromptVersionPayload {
                    target_version_number: 1,
                    changelog: Some("回滚至 v1 原始反推".to_string()),
                },
            )
        })
        .expect("rollback to v1");
    assert_eq!(rolled_back.version_count, 3);
    assert_eq!(rolled_back.versions.len(), 3);
    let latest_v3 = rolled_back.latest_version.as_ref().unwrap();
    assert_eq!(latest_v3.version_number, 3);
    assert_eq!(latest_v3.prompt_en, reverse_v1.prompt_en);

    // 7. Export project as Markdown and JSON and verify generated artifacts
    let (proj_detail, export_bundles) = state
        .with_db(|conn| db::load_project_export_bundles(conn, &state, &project.summary.id))
        .expect("load export bundles");

    let md_export = storage::export_project_package(
        &state,
        &proj_detail,
        &export_bundles,
        ExportFormat::Markdown,
        Some(export_dir.path().to_str().expect("utf8")),
    )
    .expect("export markdown");
    let md_path = Path::new(md_export.written_path.as_deref().expect("md written_path"));
    assert!(md_path.is_file());
    assert!(md_export.content.contains("黄昏长廊电影静帧"));
    assert!(md_export.content.contains("回滚至 v1 原始反推"));

    let json_export = storage::export_project_package(
        &state,
        &proj_detail,
        &export_bundles,
        ExportFormat::Json,
        Some(export_dir.path().to_str().expect("utf8")),
    )
    .expect("export json");
    let json_path = Path::new(json_export.written_path.as_deref().expect("json written_path"));
    assert!(json_path.is_file());

    let parsed: ExportPackage =
        serde_json::from_str(&json_export.content).expect("parse ExportPackage");
    assert_eq!(parsed.schema_version, "1.0");
    assert_eq!(parsed.source, "OrigiCue-Desktop");
    assert_eq!(parsed.prompts.len(), 1);
    assert_eq!(parsed.prompts[0].latest_version_number, 3);
    assert_eq!(parsed.prompts[0].versions.len(), 3);

    // Verify bundled relative media file exists inside the export folder
    let bundled_media = parsed.prompts[0].versions[0]
        .media_path
        .as_deref()
        .expect("bundled media_path");
    assert!(bundled_media.starts_with("media/"));
    assert!(json_path.parent().unwrap().join(bundled_media).is_file());
    assert!(!json_export
        .content
        .contains(&data_dir.path().to_string_lossy().to_string()));
}
