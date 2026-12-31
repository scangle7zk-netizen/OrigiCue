//! SQLite schema initialization, versioned migrations, seed data, and repository helpers.
//! Owned by `rust-core`.

pub mod boards_repo;
pub mod knowledge_repo;
pub mod migrations;
pub mod projects_repo;
pub mod prompts_repo;
pub mod seed;
pub mod settings_repo;

use chrono::Utc;
use rusqlite::Connection;
use uuid::Uuid;

use crate::error::AppResult;
use crate::models::{
    BoardMapDirection, BoardMapEdgeType, BoardMapNodeType, BoardTemplateId, BoardViewMode,
    KnowledgeCaptureSource, KnowledgeItemKind, KnowledgeItemStatus, MediaKind, ProjectCategory,
    ProjectLicense, ProjectVisibility, PromptModality, PromptSourceType, ProviderKind, StyleBias,
    ThemeMode, UiMode,
};

pub use boards_repo::{
    apply_generated_board_map, batch_update_board_map_layout, builtin_board_templates,
    create_board, create_board_item, create_board_map, delete_board, delete_board_item,
    delete_board_map, delete_board_map_edge, delete_board_map_node, get_board, get_board_item,
    get_board_map, link_board_item_knowledge, list_board_items, list_board_maps, list_boards,
    load_board_export_bundle, patch_board_item_field, update_board, update_board_item,
    update_board_map, upsert_board_map_edge, upsert_board_map_node,
};

pub use knowledge_repo::{
    apply_knowledge_organize_result, apply_knowledge_organize_result_with_meta,
    apply_knowledge_organize_result_with_options, batch_update_knowledge_items,
    create_knowledge_item, delete_knowledge_category, delete_knowledge_item, delete_knowledge_tag,
    get_knowledge_item, list_knowledge_categories, list_knowledge_items, list_knowledge_tags,
    merge_knowledge_tags, rename_knowledge_tag, reorder_knowledge_categories,
    save_knowledge_to_project, save_reverse_to_knowledge, undo_knowledge_organize,
    update_knowledge_item, update_knowledge_link_metadata, upsert_knowledge_category,
};
pub use migrations::{current_schema_version, run_migrations};
pub use projects_repo::{
    create_project, delete_project, get_project, list_projects, load_project_export_bundles,
    project_exists, touch_project_updated_at, update_project,
};
pub use prompts_repo::{
    create_prompt, create_prompt_version, delete_prompt, get_media_asset_by_path, get_prompt,
    list_prompt_versions, list_prompts, record_media_asset, rollback_prompt_version,
    save_reverse_to_project, update_prompt,
};
pub use settings_repo::{
    delete_provider_record, get_app_settings, get_provider_record, list_provider_records,
    normalize_optional_semver, provider_exists, record_last_update_check_at, save_app_settings,
    set_skipped_update_version, touch_provider_updated_at, upsert_provider_record,
    validate_settings_update_endpoint_url,
};

/// Initializes SQLite pragmas, runs versioned migrations (v1 -> v7), and seeds default
/// `app_settings`, 6 built-in providers, 7 starter knowledge categories, starter projects,
/// and 1 demo custom board (first launch only).
pub fn init_database(conn: &Connection) -> AppResult<()> {
    migrations::run_migrations(conn)?;
    seed::seed_defaults(conn)?;
    Ok(())
}

// --- Shared DB Helpers ---

pub(crate) fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

pub(crate) fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::new_v4().simple())
}

pub(crate) fn escape_like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    format!("%{escaped}%")
}

pub(crate) fn sanitize_tags(tags: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned: String = trimmed.chars().take(48).collect();
        if !result
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(&cleaned))
        {
            result.push(cleaned);
        }
        if result.len() >= 24 {
            break;
        }
    }
    result
}

pub(crate) fn parse_string_vec_json(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

pub(crate) fn project_category_to_str(val: ProjectCategory) -> &'static str {
    match val {
        ProjectCategory::AiArt => "AI_ART",
        ProjectCategory::AiVideo => "AI_VIDEO",
        ProjectCategory::AgentDev => "AGENT_DEV",
        ProjectCategory::General => "GENERAL",
    }
}

pub(crate) fn parse_project_category(raw: &str) -> ProjectCategory {
    match raw.trim().to_ascii_uppercase().as_str() {
        "AI_ART" => ProjectCategory::AiArt,
        "AI_VIDEO" => ProjectCategory::AiVideo,
        "AGENT_DEV" => ProjectCategory::AgentDev,
        _ => ProjectCategory::General,
    }
}

pub(crate) fn project_visibility_to_str(val: ProjectVisibility) -> &'static str {
    match val {
        ProjectVisibility::Private => "PRIVATE",
        ProjectVisibility::Public => "PUBLIC",
    }
}

pub(crate) fn parse_project_visibility(raw: &str) -> ProjectVisibility {
    match raw.trim().to_ascii_uppercase().as_str() {
        "PUBLIC" => ProjectVisibility::Public,
        _ => ProjectVisibility::Private,
    }
}

pub(crate) fn project_license_to_str(val: ProjectLicense) -> &'static str {
    match val {
        ProjectLicense::Mit => "MIT",
        ProjectLicense::CcBy4 => "CC-BY-4.0",
        ProjectLicense::Cc0 => "CC0",
        ProjectLicense::AllRightsReserved => "All-Rights-Reserved",
    }
}

pub(crate) fn parse_project_license(raw: &str) -> ProjectLicense {
    match raw.trim() {
        "MIT" => ProjectLicense::Mit,
        "CC-BY-4.0" => ProjectLicense::CcBy4,
        "CC0" => ProjectLicense::Cc0,
        _ => ProjectLicense::AllRightsReserved,
    }
}

pub(crate) fn prompt_modality_to_str(val: PromptModality) -> &'static str {
    match val {
        PromptModality::Image => "IMAGE",
        PromptModality::Video => "VIDEO",
        PromptModality::Text => "TEXT",
        PromptModality::System => "SYSTEM",
    }
}

pub(crate) fn parse_prompt_modality(raw: &str) -> PromptModality {
    match raw.trim().to_ascii_uppercase().as_str() {
        "IMAGE" => PromptModality::Image,
        "VIDEO" => PromptModality::Video,
        "TEXT" => PromptModality::Text,
        "SYSTEM" => PromptModality::System,
        _ => PromptModality::Image,
    }
}

pub(crate) fn prompt_source_type_to_str(val: PromptSourceType) -> &'static str {
    match val {
        PromptSourceType::Manual => "MANUAL",
        PromptSourceType::ReverseImage => "REVERSE_IMAGE",
        PromptSourceType::ReverseVideo => "REVERSE_VIDEO",
    }
}

pub(crate) fn parse_prompt_source_type(raw: &str) -> PromptSourceType {
    match raw.trim().to_ascii_uppercase().as_str() {
        "REVERSE_IMAGE" => PromptSourceType::ReverseImage,
        "REVERSE_VIDEO" => PromptSourceType::ReverseVideo,
        _ => PromptSourceType::Manual,
    }
}

pub(crate) fn media_kind_to_str(val: MediaKind) -> &'static str {
    match val {
        MediaKind::Image => "IMAGE",
        MediaKind::Video => "VIDEO",
    }
}

pub(crate) fn parse_media_kind(raw: &str) -> MediaKind {
    match raw.trim().to_ascii_uppercase().as_str() {
        "VIDEO" => MediaKind::Video,
        _ => MediaKind::Image,
    }
}

pub(crate) fn style_bias_to_str(val: StyleBias) -> &'static str {
    match val {
        StyleBias::Photorealistic => "PHOTOREALISTIC",
        StyleBias::Anime => "ANIME",
        StyleBias::Render3d => "RENDER_3D",
        StyleBias::Cinematic => "CINEMATIC",
    }
}

pub(crate) fn parse_style_bias(raw: &str) -> StyleBias {
    match raw.trim().to_ascii_uppercase().as_str() {
        "ANIME" => StyleBias::Anime,
        "RENDER_3D" => StyleBias::Render3d,
        "CINEMATIC" => StyleBias::Cinematic,
        _ => StyleBias::Photorealistic,
    }
}

pub(crate) fn theme_mode_to_str(val: ThemeMode) -> &'static str {
    match val {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    }
}

pub(crate) fn parse_theme_mode(raw: &str) -> ThemeMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => ThemeMode::System,
    }
}

pub(crate) fn ui_mode_to_str(val: UiMode) -> &'static str {
    match val {
        UiMode::Standard => "standard",
        UiMode::Minimal => "minimal",
    }
}

pub(crate) fn parse_ui_mode(raw: &str) -> UiMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "minimal" => UiMode::Minimal,
        _ => UiMode::Standard,
    }
}

pub(crate) fn provider_kind_to_str(val: ProviderKind) -> &'static str {
    match val {
        ProviderKind::Mock => "mock",
        ProviderKind::OpenaiCompatible => "openai_compatible",
        ProviderKind::Gemini => "gemini",
        ProviderKind::Anthropic => "anthropic",
        ProviderKind::ClipboardBridge => "clipboard_bridge",
        ProviderKind::CliBridge => "cli_bridge",
    }
}

pub(crate) fn parse_provider_kind(raw: &str) -> ProviderKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "openai_compatible" => ProviderKind::OpenaiCompatible,
        "gemini" => ProviderKind::Gemini,
        "anthropic" => ProviderKind::Anthropic,
        "clipboard_bridge" => ProviderKind::ClipboardBridge,
        "cli_bridge" => ProviderKind::CliBridge,
        _ => ProviderKind::Mock,
    }
}

pub(crate) fn knowledge_kind_to_str(val: KnowledgeItemKind) -> &'static str {
    match val {
        KnowledgeItemKind::Note => "note",
        KnowledgeItemKind::Link => "link",
        KnowledgeItemKind::Image => "image",
        KnowledgeItemKind::Video => "video",
        KnowledgeItemKind::Prompt => "prompt",
        KnowledgeItemKind::Mixed => "mixed",
    }
}

pub(crate) fn parse_knowledge_kind(raw: &str) -> KnowledgeItemKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "link" => KnowledgeItemKind::Link,
        "image" => KnowledgeItemKind::Image,
        "video" => KnowledgeItemKind::Video,
        "prompt" => KnowledgeItemKind::Prompt,
        "mixed" => KnowledgeItemKind::Mixed,
        _ => KnowledgeItemKind::Note,
    }
}

pub(crate) fn knowledge_status_to_str(val: KnowledgeItemStatus) -> &'static str {
    match val {
        KnowledgeItemStatus::Inbox => "inbox",
        KnowledgeItemStatus::Organized => "organized",
        KnowledgeItemStatus::Archived => "archived",
    }
}

pub(crate) fn parse_knowledge_status(raw: &str) -> KnowledgeItemStatus {
    match raw.trim().to_ascii_lowercase().as_str() {
        "organized" => KnowledgeItemStatus::Organized,
        "archived" => KnowledgeItemStatus::Archived,
        _ => KnowledgeItemStatus::Inbox,
    }
}

pub(crate) fn knowledge_capture_source_to_str(val: KnowledgeCaptureSource) -> &'static str {
    match val {
        KnowledgeCaptureSource::QuickWindow => "quick_window",
        KnowledgeCaptureSource::MainBar => "main_bar",
        KnowledgeCaptureSource::Dropzone => "dropzone",
        KnowledgeCaptureSource::DragDrop => "drag_drop",
        KnowledgeCaptureSource::ReverseResult => "reverse_result",
        KnowledgeCaptureSource::BrowserExtension => "browser_extension",
    }
}

pub(crate) fn parse_knowledge_capture_source(raw: &str) -> KnowledgeCaptureSource {
    match raw.trim().to_ascii_lowercase().as_str() {
        "quick_window" => KnowledgeCaptureSource::QuickWindow,
        "dropzone" => KnowledgeCaptureSource::Dropzone,
        "drag_drop" => KnowledgeCaptureSource::DragDrop,
        "reverse_result" => KnowledgeCaptureSource::ReverseResult,
        "browser_extension" => KnowledgeCaptureSource::BrowserExtension,
        _ => KnowledgeCaptureSource::MainBar,
    }
}

pub(crate) fn board_template_id_to_str(val: BoardTemplateId) -> &'static str {
    match val {
        BoardTemplateId::Movies => "movies",
        BoardTemplateId::Anime => "anime",
        BoardTemplateId::Books => "books",
        BoardTemplateId::Games => "games",
        BoardTemplateId::Blank => "blank",
    }
}

pub(crate) fn parse_board_template_id(raw: &str) -> Option<BoardTemplateId> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "movies" => Some(BoardTemplateId::Movies),
        "anime" => Some(BoardTemplateId::Anime),
        "books" => Some(BoardTemplateId::Books),
        "games" => Some(BoardTemplateId::Games),
        "blank" => Some(BoardTemplateId::Blank),
        _ => None,
    }
}

pub(crate) fn board_view_mode_to_str(val: BoardViewMode) -> &'static str {
    match val {
        BoardViewMode::Cards => "cards",
        BoardViewMode::Table => "table",
        BoardViewMode::Map => "map",
    }
}

pub(crate) fn parse_board_view_mode(raw: &str) -> BoardViewMode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "table" => BoardViewMode::Table,
        "map" => BoardViewMode::Map,
        _ => BoardViewMode::Cards,
    }
}

pub(crate) fn board_map_direction_to_str(val: BoardMapDirection) -> &'static str {
    match val {
        BoardMapDirection::Lr => "LR",
        BoardMapDirection::Tb => "TB",
    }
}

pub(crate) fn parse_board_map_direction(raw: &str) -> BoardMapDirection {
    match raw.trim().to_ascii_uppercase().as_str() {
        "TB" => BoardMapDirection::Tb,
        _ => BoardMapDirection::Lr,
    }
}

pub(crate) fn board_map_node_type_to_str(val: BoardMapNodeType) -> &'static str {
    match val {
        BoardMapNodeType::Item => "item",
        BoardMapNodeType::Group => "group",
        BoardMapNodeType::Note => "note",
    }
}

pub(crate) fn parse_board_map_node_type(raw: &str) -> BoardMapNodeType {
    match raw.trim().to_ascii_lowercase().as_str() {
        "group" => BoardMapNodeType::Group,
        "note" => BoardMapNodeType::Note,
        _ => BoardMapNodeType::Item,
    }
}

pub(crate) fn board_map_edge_type_to_str(val: BoardMapEdgeType) -> &'static str {
    match val {
        BoardMapEdgeType::Sequel => "sequel",
        BoardMapEdgeType::Prequel => "prequel",
        BoardMapEdgeType::Spinoff => "spinoff",
        BoardMapEdgeType::Order => "order",
        BoardMapEdgeType::Related => "related",
        BoardMapEdgeType::Custom => "custom",
    }
}

pub(crate) fn parse_board_map_edge_type(raw: &str) -> BoardMapEdgeType {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sequel" => BoardMapEdgeType::Sequel,
        "prequel" => BoardMapEdgeType::Prequel,
        "spinoff" => BoardMapEdgeType::Spinoff,
        "order" => BoardMapEdgeType::Order,
        "custom" => BoardMapEdgeType::Custom,
        _ => BoardMapEdgeType::Related,
    }
}
