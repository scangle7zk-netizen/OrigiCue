//! Shared Rust domain DTOs, enums, payloads, and event constants.
//! Owned by `architect`; 100% aligned with `docs/ipc-contract.md` and `src/types/**`.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};

/// Deserializes a tri-state JSON field (`Option<Option<T>>`):
/// - field omitted (via `#[serde(default)]`) -> `None` (leave unchanged)
/// - field explicitly `null` -> `Some(None)` (clear field)
/// - field set to a value -> `Some(Some(value))` (update field)
fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

// --- Shared Constants ---

pub const APP_NAME: &str = "OrigiCue";
pub const KEYRING_SERVICE_NAME: &str = "com.origicue.desktop";

pub const DEFAULT_GEMINI_MODEL: &str = "gemini-4-hydrogen";
pub const DEFAULT_GLOBAL_SHORTCUT: &str = "Ctrl+Shift+O";
pub const MAX_VIDEO_SIZE_MB: u32 = 200;
pub const MAX_VIDEO_DURATION_SEC: u32 = 180;
pub const DEFAULT_VIDEO_KEYFRAME_COUNT: u32 = 6;

pub const PROVIDER_ID_MOCK: &str = "builtin-mock";
pub const PROVIDER_ID_GEMINI: &str = "builtin-gemini";
pub const PROVIDER_ID_OPENAI: &str = "builtin-openai";
pub const PROVIDER_ID_ANTHROPIC: &str = "builtin-anthropic";
pub const PROVIDER_ID_CLIPBOARD: &str = "builtin-clipboard";
pub const PROVIDER_ID_CLI: &str = "builtin-cli";

pub const EVENT_MEDIA_PROGRESS: &str = "origicue://media-progress";
pub const EVENT_REVERSE_PROGRESS: &str = "origicue://reverse-progress";
pub const EVENT_QUICK_OPEN: &str = "origicue://quick-open";
pub const EVENT_CLIPBOARD_DETECTED: &str = "origicue://clipboard-detected";
pub const EVENT_SETTINGS_CHANGED: &str = "origicue://settings-changed";
pub const EVENT_ORGANIZE_PROGRESS: &str = "origicue://organize-progress";
pub const EVENT_KNOWLEDGE_CHANGED: &str = "origicue://knowledge-changed";
pub const EVENT_DROPZONE_CAPTURED: &str = "origicue://dropzone-captured";
pub const EVENT_UPDATE_PROGRESS: &str = "origicue://update-progress";
pub const EVENT_BOARD_CHANGED: &str = "origicue://board-changed";
pub const EVENT_BOARD_AI_PROGRESS: &str = "origicue://board-ai-progress";

pub const DEFAULT_UPDATE_ENDPOINT: &str =
    "https://github.com/scangle7zk-netizen/OrigiCue/releases/latest/download/latest.json";

fn default_organize_provider_id() -> String {
    PROVIDER_ID_MOCK.to_string()
}

fn default_organize_model() -> String {
    "mock-v1".to_string()
}

fn default_auto_check_updates() -> bool {
    true
}

// --- Domain Enums ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectCategory {
    AiArt,
    AiVideo,
    AgentDev,
    #[default]
    General,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectVisibility {
    #[default]
    Private,
    Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProjectLicense {
    #[serde(rename = "MIT")]
    Mit,
    #[serde(rename = "CC-BY-4.0")]
    CcBy4,
    #[serde(rename = "CC0")]
    Cc0,
    #[default]
    #[serde(rename = "All-Rights-Reserved")]
    AllRightsReserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PromptModality {
    #[default]
    Image,
    Video,
    Text,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PromptSourceType {
    #[default]
    Manual,
    ReverseImage,
    ReverseVideo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StyleBias {
    #[default]
    Photorealistic,
    Anime,
    #[serde(rename = "RENDER_3D")]
    Render3d,
    Cinematic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    #[default]
    Standard,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Mock,
    OpenaiCompatible,
    Gemini,
    Anthropic,
    ClipboardBridge,
    CliBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Markdown,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataDirSubpath {
    Media,
    Logs,
    Cache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FfmpegSource {
    Custom,
    SystemPath,
    WindowsRegistry,
    WingetOrFallback,
    #[default]
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuickWindowMode {
    #[default]
    Capture,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeItemKind {
    #[default]
    Note,
    Link,
    Image,
    Video,
    Prompt,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeItemStatus {
    #[default]
    Inbox,
    Organized,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeCaptureSource {
    QuickWindow,
    #[default]
    MainBar,
    Dropzone,
    DragDrop,
    ReverseResult,
    BrowserExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LinkMetadataStatus {
    #[default]
    Pending,
    Fetched,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeSortBy {
    #[default]
    PinnedUpdatedDesc,
    UpdatedDesc,
    CreatedDesc,
    CreatedAsc,
    TitleAsc,
}

// --- Reverse Analysis DTOs ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseStructuredTags {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lighting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_motion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mood: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseTargetPresets {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midjourney: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stable_diffusion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sora: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub veo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseResult {
    pub request_id: String,
    pub title: String,
    pub modality: MediaKind,
    pub source_type: PromptSourceType,
    pub target_model: String,
    pub style_bias: StyleBias,
    pub prompt_en: String,
    pub prompt_zh: String,
    pub negative_prompt: String,
    pub structured_tags: ReverseStructuredTags,
    pub target_presets: ReverseTargetPresets,
    pub tags: Vec<String>,
    pub media_path: String,
    pub media_absolute_path: String,
    pub thumbnail_path: Option<String>,
    pub thumbnail_absolute_path: Option<String>,
    pub keyframe_paths: Vec<String>,
    pub duration_sec: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub provider_id: String,
    pub provider_kind: ProviderKind,
    pub model_used: String,
    pub elapsed_ms: u64,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseRequest {
    pub request_id: Option<String>,
    pub media_path: String,
    pub media_kind: MediaKind,
    pub style_bias: StyleBias,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub notes: Option<String>,
    pub keyframe_paths: Option<Vec<String>>,
    pub contact_sheet_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefineReverseRequest {
    pub request_id: Option<String>,
    pub previous_result: ReverseResult,
    pub instruction: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub style_bias: Option<StyleBias>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelListResult {
    pub provider_id: String,
    pub models: Vec<String>,
    pub from_remote: bool,
    pub notice: Option<String>,
}

// --- Provider & Settings DTOs ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub supports_image: bool,
    pub supports_native_video: bool,
    pub supports_keyframe_video: bool,
    pub supports_json_schema: bool,
    pub supports_streaming: bool,
    pub requires_api_key: bool,
    pub experimental: bool,
    #[serde(default)]
    pub supports_organize: bool,
}

impl ProviderCapabilities {
    pub fn for_kind(kind: ProviderKind) -> Self {
        match kind {
            ProviderKind::Mock => Self {
                supports_image: true,
                supports_native_video: true,
                supports_keyframe_video: true,
                supports_json_schema: true,
                supports_streaming: false,
                requires_api_key: false,
                experimental: false,
                supports_organize: true,
            },
            ProviderKind::Gemini => Self {
                supports_image: true,
                supports_native_video: true,
                supports_keyframe_video: true,
                supports_json_schema: true,
                supports_streaming: true,
                requires_api_key: true,
                experimental: false,
                supports_organize: true,
            },
            ProviderKind::OpenaiCompatible => Self {
                supports_image: true,
                supports_native_video: false,
                supports_keyframe_video: true,
                supports_json_schema: true,
                supports_streaming: true,
                requires_api_key: true,
                experimental: false,
                supports_organize: true,
            },
            ProviderKind::Anthropic => Self {
                supports_image: true,
                supports_native_video: false,
                supports_keyframe_video: true,
                supports_json_schema: false,
                supports_streaming: true,
                requires_api_key: true,
                experimental: false,
                supports_organize: true,
            },
            ProviderKind::ClipboardBridge => Self {
                supports_image: true,
                supports_native_video: false,
                supports_keyframe_video: true,
                supports_json_schema: false,
                supports_streaming: false,
                requires_api_key: false,
                experimental: false,
                supports_organize: true,
            },
            ProviderKind::CliBridge => Self {
                supports_image: true,
                supports_native_video: false,
                supports_keyframe_video: true,
                supports_json_schema: false,
                supports_streaming: false,
                requires_api_key: false,
                experimental: true,
                supports_organize: false,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub builtin: bool,
    pub enabled: bool,
    pub base_url: Option<String>,
    pub default_model: String,
    pub available_models: Vec<String>,
    pub timeout_sec: u32,
    pub capabilities: ProviderCapabilities,
    pub has_api_key: bool,
    pub masked_api_key: Option<String>,
    pub cli_command: Option<String>,
    pub cli_args_template: Option<Vec<String>>,
    pub extra_headers: Option<HashMap<String, String>>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertProviderPayload {
    pub id: Option<String>,
    pub name: String,
    pub kind: ProviderKind,
    pub enabled: Option<bool>,
    pub base_url: Option<String>,
    pub default_model: String,
    pub available_models: Option<Vec<String>>,
    pub timeout_sec: Option<u32>,
    pub cli_command: Option<String>,
    pub cli_args_template: Option<Vec<String>>,
    pub extra_headers: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSecretStatus {
    pub provider_id: String,
    pub has_api_key: bool,
    pub masked_api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    pub provider_id: String,
    pub provider_kind: ProviderKind,
    pub model: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub message: String,
    pub details: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub image_provider_id: String,
    pub image_model: String,
    pub video_provider_id: String,
    pub video_model: String,
    pub default_style_bias: StyleBias,
    pub max_video_size_mb: u32,
    pub max_video_duration_sec: u32,
    pub video_keyframe_count: u32,
    pub ffmpeg_custom_path: Option<String>,
    pub minimize_to_tray_on_close: bool,
    pub global_shortcut: String,
    pub theme: ThemeMode,
    pub default_project_id: Option<String>,
    pub enable_experimental_cli_bridge: bool,
    #[serde(default = "default_organize_provider_id")]
    pub default_organize_provider_id: String,
    #[serde(default = "default_organize_model")]
    pub default_organize_model: String,
    #[serde(default)]
    pub dropzone_enabled: bool,
    #[serde(default)]
    pub ui_mode: UiMode,
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub update_endpoint_url: Option<String>,
    #[serde(default)]
    pub skipped_update_version: Option<String>,
    #[serde(default)]
    pub last_update_check_at: Option<String>,
    #[serde(default = "default_auto_check_updates")]
    pub knowledge_ctrl_drag_select: bool,
    #[serde(default = "default_auto_check_updates")]
    pub knowledge_shift_range_select: bool,
    #[serde(default)]
    pub knowledge_quick_trash_visible: bool,
    pub updated_at: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            image_provider_id: PROVIDER_ID_MOCK.to_string(),
            image_model: "mock-v1".to_string(),
            video_provider_id: PROVIDER_ID_MOCK.to_string(),
            video_model: "mock-v1".to_string(),
            default_style_bias: StyleBias::Photorealistic,
            max_video_size_mb: MAX_VIDEO_SIZE_MB,
            max_video_duration_sec: MAX_VIDEO_DURATION_SEC,
            video_keyframe_count: DEFAULT_VIDEO_KEYFRAME_COUNT,
            ffmpeg_custom_path: None,
            minimize_to_tray_on_close: true,
            global_shortcut: DEFAULT_GLOBAL_SHORTCUT.to_string(),
            theme: ThemeMode::System,
            default_project_id: None,
            enable_experimental_cli_bridge: false,
            default_organize_provider_id: default_organize_provider_id(),
            default_organize_model: default_organize_model(),
            dropzone_enabled: false,
            ui_mode: UiMode::Standard,
            auto_check_updates: default_auto_check_updates(),
            update_endpoint_url: None,
            skipped_update_version: None,
            last_update_check_at: None,
            knowledge_ctrl_drag_select: true,
            knowledge_shift_range_select: true,
            knowledge_quick_trash_visible: false,
            updated_at: chrono::Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsPayload {
    pub image_provider_id: Option<String>,
    pub image_model: Option<String>,
    pub video_provider_id: Option<String>,
    pub video_model: Option<String>,
    pub default_style_bias: Option<StyleBias>,
    pub max_video_size_mb: Option<u32>,
    pub max_video_duration_sec: Option<u32>,
    pub video_keyframe_count: Option<u32>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub ffmpeg_custom_path: Option<Option<String>>,
    pub minimize_to_tray_on_close: Option<bool>,
    pub global_shortcut: Option<String>,
    pub theme: Option<ThemeMode>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub default_project_id: Option<Option<String>>,
    pub enable_experimental_cli_bridge: Option<bool>,
    pub default_organize_provider_id: Option<String>,
    pub default_organize_model: Option<String>,
    pub dropzone_enabled: Option<bool>,
    pub ui_mode: Option<UiMode>,
    pub auto_check_updates: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub update_endpoint_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub skipped_update_version: Option<Option<String>>,
    pub knowledge_ctrl_drag_select: Option<bool>,
    pub knowledge_shift_range_select: Option<bool>,
    pub knowledge_quick_trash_visible: Option<bool>,
}

// --- Media & FFmpeg DTOs ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegStatus {
    pub available: bool,
    pub version: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub source: FfmpegSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub media_kind: MediaKind,
    pub relative_path: String,
    pub absolute_path: String,
    pub thumbnail_relative_path: Option<String>,
    pub thumbnail_absolute_path: Option<String>,
    pub original_filename: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_sec: Option<f64>,
    pub ffmpeg_used: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMediaFilePayload {
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreprocessVideoPayload {
    pub request_id: Option<String>,
    pub media_path: String,
    pub max_keyframes: Option<u32>,
    pub generate_contact_sheet: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoKeyframeItem {
    pub index: u32,
    pub timestamp_sec: f64,
    pub relative_path: String,
    pub absolute_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPreprocessResult {
    pub media_path: String,
    pub cover_relative_path: Option<String>,
    pub cover_absolute_path: Option<String>,
    pub keyframes: Vec<VideoKeyframeItem>,
    pub contact_sheet_relative_path: Option<String>,
    pub contact_sheet_absolute_path: Option<String>,
    pub duration_sec: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub ffmpeg_used: bool,
    pub notice: Option<String>,
}

// --- Clipboard & Desktop DTOs ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardInspection {
    pub has_image: bool,
    #[serde(default)]
    pub image_hash: Option<String>,
    pub media_file_path: Option<String>,
    pub has_json_candidate: bool,
    pub text_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBridgePreparePayload {
    pub media_path: String,
    pub media_kind: MediaKind,
    pub style_bias: StyleBias,
    pub notes: Option<String>,
    #[serde(default)]
    pub contact_sheet_path: Option<String>,
    pub copy_to_clipboard: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBridgePackage {
    pub prompt_text: String,
    pub media_absolute_path: String,
    pub copied_to_clipboard: bool,
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBridgeParsePayload {
    pub raw_text: Option<String>,
    pub media_path: String,
    pub media_kind: MediaKind,
    pub style_bias: StyleBias,
    pub provider_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub app_name: String,
    pub app_version: String,
    pub data_dir: String,
    pub db_path: String,
    pub media_dir: String,
    pub platform: String,
    pub arch: String,
    pub ffmpeg_status: FfmpegStatus,
}

// --- Project, Prompt, Version & Export DTOs ---

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub cover_media_path: Option<String>,
    pub cover_media_absolute_path: Option<String>,
    pub category: ProjectCategory,
    pub tags: Vec<String>,
    pub visibility: ProjectVisibility,
    pub is_open_source: bool,
    pub license: ProjectLicense,
    pub prompt_count: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptVersion {
    pub id: String,
    pub prompt_id: String,
    pub version_number: u32,
    pub prompt_en: String,
    pub prompt_zh: String,
    pub negative_prompt: String,
    pub system_prompt: String,
    pub structured_tags: ReverseStructuredTags,
    pub target_presets: Option<ReverseTargetPresets>,
    pub media_path: Option<String>,
    pub media_absolute_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub thumbnail_absolute_path: Option<String>,
    pub provider_id: Option<String>,
    pub model_used: Option<String>,
    pub changelog: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptSummary {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub modality: PromptModality,
    pub target_model: String,
    pub tags: Vec<String>,
    pub source_type: PromptSourceType,
    pub version_count: u32,
    pub latest_version_number: u32,
    pub latest_media_path: Option<String>,
    pub latest_media_absolute_path: Option<String>,
    pub latest_thumbnail_path: Option<String>,
    pub latest_thumbnail_absolute_path: Option<String>,
    pub latest_prompt_preview: String,
    pub latest_copy_text: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptParentProject {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub category: ProjectCategory,
    pub visibility: ProjectVisibility,
    pub is_open_source: bool,
    pub license: ProjectLicense,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptDetail {
    pub id: String,
    pub project_id: String,
    pub project: PromptParentProject,
    pub title: String,
    pub modality: PromptModality,
    pub target_model: String,
    pub tags: Vec<String>,
    pub source_type: PromptSourceType,
    pub version_count: u32,
    pub versions: Vec<PromptVersion>,
    pub latest_version: Option<PromptVersion>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    #[serde(flatten)]
    pub summary: ProjectSummary,
    pub readme: String,
    pub prompts: Vec<PromptSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectsQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub visibility: Option<String>,
    pub open_source_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectPayload {
    pub name: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub readme: Option<String>,
    pub cover_media_path: Option<String>,
    pub category: Option<ProjectCategory>,
    pub tags: Option<Vec<String>>,
    pub visibility: Option<ProjectVisibility>,
    pub is_open_source: Option<bool>,
    pub license: Option<ProjectLicense>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectPayload {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub readme: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub cover_media_path: Option<Option<String>>,
    pub category: Option<ProjectCategory>,
    pub tags: Option<Vec<String>>,
    pub visibility: Option<ProjectVisibility>,
    pub is_open_source: Option<bool>,
    pub license: Option<ProjectLicense>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPromptsQuery {
    pub project_id: Option<String>,
    pub q: Option<String>,
    pub modality: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePromptPayload {
    pub project_id: String,
    pub title: String,
    pub modality: Option<PromptModality>,
    pub target_model: Option<String>,
    pub tags: Option<Vec<String>>,
    pub source_type: Option<PromptSourceType>,
    pub prompt_en: Option<String>,
    pub prompt_zh: Option<String>,
    pub negative_prompt: Option<String>,
    pub system_prompt: Option<String>,
    pub structured_tags: Option<ReverseStructuredTags>,
    pub target_presets: Option<ReverseTargetPresets>,
    pub media_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub provider_id: Option<String>,
    pub model_used: Option<String>,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePromptPayload {
    pub title: Option<String>,
    pub modality: Option<PromptModality>,
    pub target_model: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePromptVersionPayload {
    pub prompt_en: Option<String>,
    pub prompt_zh: Option<String>,
    pub negative_prompt: Option<String>,
    pub system_prompt: Option<String>,
    pub structured_tags: Option<ReverseStructuredTags>,
    pub target_presets: Option<ReverseTargetPresets>,
    pub media_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub provider_id: Option<String>,
    pub model_used: Option<String>,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackPromptVersionPayload {
    pub target_version_number: u32,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveReverseToProjectPayload {
    pub project_id: String,
    pub target_prompt_id: Option<String>,
    pub title: Option<String>,
    pub target_model: Option<String>,
    pub tags: Option<Vec<String>>,
    pub changelog: Option<String>,
    pub reverse_result: ReverseResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportProjectPayload {
    pub project_id: String,
    pub format: ExportFormat,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub format: ExportFormat,
    pub filename: String,
    pub written_path: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPackageProject {
    pub name: String,
    pub slug: String,
    pub description: String,
    pub readme: String,
    pub category: ProjectCategory,
    pub tags: Vec<String>,
    pub visibility: ProjectVisibility,
    pub is_open_source: bool,
    pub license: ProjectLicense,
    pub cover_media_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPackagePrompt {
    pub id: String,
    pub title: String,
    pub modality: PromptModality,
    pub target_model: String,
    pub tags: Vec<String>,
    pub source_type: PromptSourceType,
    pub latest_version_number: u32,
    pub versions: Vec<PromptVersion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPackage {
    pub schema_version: String,
    pub exported_at: String,
    pub source: String,
    pub project: ExportPackageProject,
    pub prompts: Vec<ExportPackagePrompt>,
}

// --- Tauri Event Payloads ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaProgressStage {
    Probing,
    ExtractingCover,
    ExtractingKeyframes,
    StitchingContactSheet,
    Completed,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProgressEvent {
    pub request_id: String,
    pub stage: MediaProgressStage,
    pub progress: u8,
    pub message: String,
    pub current_frame: Option<u32>,
    pub total_frames: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverseProgressStage {
    Preparing,
    PreprocessingMedia,
    CallingProvider,
    ParsingOutput,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseProgressEvent {
    pub request_id: String,
    pub provider_id: String,
    pub model: String,
    pub stage: ReverseProgressStage,
    pub progress: u8,
    pub message: String,
    pub partial_text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickOpenSource {
    Shortcut,
    Tray,
    Command,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickOpenEvent {
    pub source: QuickOpenSource,
    #[serde(default)]
    pub mode: QuickWindowMode,
    pub clipboard_hint: Option<ClipboardInspection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardDetectedEvent {
    pub has_image: bool,
    pub has_media_path: bool,
    pub has_json_candidate: bool,
    pub preview_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsChangedEvent {
    pub theme: ThemeMode,
    pub global_shortcut: String,
    pub minimize_to_tray_on_close: bool,
    #[serde(default)]
    pub dropzone_enabled: bool,
    #[serde(default)]
    pub ui_mode: UiMode,
}

// --- Personal Knowledge Base / Inspiration Box DTOs (V1) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkMetadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub site_name: Option<String>,
    pub image_media_path: Option<String>,
    pub image_absolute_path: Option<String>,
    pub canonical_url: Option<String>,
    pub fetched_at: Option<String>,
    pub status: LinkMetadataStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreOrganizeSnapshot {
    pub title: String,
    pub summary: String,
    pub category_id: Option<String>,
    pub tags: Vec<String>,
    pub status: KnowledgeItemStatus,
    pub kind: KnowledgeItemKind,
    #[serde(default)]
    pub organized_by: Option<String>,
    #[serde(default)]
    pub organized_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeCategory {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub sort: i32,
    pub builtin: bool,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeTag {
    pub id: String,
    pub name: String,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeMediaItem {
    pub id: String,
    pub media_path: String,
    pub absolute_path: String,
    pub media_type: MediaKind,
    pub sort_order: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeItem {
    pub id: String,
    pub kind: KnowledgeItemKind,
    pub title: String,
    pub content: String,
    pub summary: String,
    pub source_url: Option<String>,
    #[serde(default)]
    pub source_domain: Option<String>,
    pub link_metadata: Option<LinkMetadata>,
    pub status: KnowledgeItemStatus,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub tags: Vec<KnowledgeTag>,
    pub media: Vec<KnowledgeMediaItem>,
    pub captured_via: KnowledgeCaptureSource,
    pub pinned: bool,
    pub favorite: bool,
    #[serde(default)]
    pub organized_by: Option<String>,
    #[serde(default)]
    pub organized_at: Option<String>,
    pub pre_organize_snapshot: Option<PreOrganizeSnapshot>,
    pub has_undo_snapshot: bool,
    pub source_project_prompt_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeQuery {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub category_id: Option<String>,
    pub tag_ids: Option<Vec<String>>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub search: Option<String>,
    pub sort: Option<KnowledgeSortBy>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeListResult {
    pub items: Vec<KnowledgeItem>,
    pub total: u32,
    pub inbox_count: u32,
    pub organized_count: u32,
    pub archived_count: u32,
    #[serde(default)]
    pub uncategorized_count: u32,
    pub total_all: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateKnowledgeItemPayload {
    pub kind: Option<KnowledgeItemKind>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub summary: Option<String>,
    pub source_url: Option<String>,
    pub link_metadata: Option<LinkMetadata>,
    pub status: Option<KnowledgeItemStatus>,
    pub category_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub media_paths: Option<Vec<String>>,
    pub captured_via: Option<KnowledgeCaptureSource>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub source_project_prompt_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKnowledgeItemPayload {
    pub kind: Option<KnowledgeItemKind>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub source_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub link_metadata: Option<Option<LinkMetadata>>,
    pub status: Option<KnowledgeItemStatus>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub category_id: Option<Option<String>>,
    pub tags: Option<Vec<String>>,
    pub media_paths: Option<Vec<String>>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchUpdateKnowledgePayload {
    pub item_ids: Vec<String>,
    pub status: Option<KnowledgeItemStatus>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub category_id: Option<Option<String>>,
    pub add_tags: Option<Vec<String>>,
    pub remove_tags: Option<Vec<String>>,
    pub delete: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertKnowledgeCategoryPayload {
    pub id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveReverseToKnowledgePayload {
    pub reverse_result: ReverseResult,
    pub title: Option<String>,
    pub category_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub status: Option<KnowledgeItemStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveKnowledgeToProjectPayload {
    pub item_id: String,
    pub project_id: String,
    pub target_prompt_id: Option<String>,
    pub title: Option<String>,
    pub modality: Option<PromptModality>,
    pub target_model: Option<String>,
    pub tags: Option<Vec<String>>,
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportKnowledgePayload {
    pub format: ExportFormat,
    pub query: Option<KnowledgeQuery>,
    pub category_id: Option<String>,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchLinkMetadataPayload {
    pub url: String,
    pub item_id: Option<String>,
    pub download_image: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeResult {
    pub title: String,
    pub summary: String,
    pub category_name: String,
    pub tags: Vec<String>,
    pub suggested_kind: KnowledgeItemKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeKnowledgeRequest {
    pub request_id: Option<String>,
    pub item_id: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instruction: Option<String>,
    #[serde(default)]
    pub overwrite_title: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeItemOutcome {
    pub request_id: String,
    pub item: KnowledgeItem,
    pub organize_result: OrganizeResult,
    pub provider_id: String,
    pub provider_kind: ProviderKind,
    pub model_used: String,
    pub elapsed_ms: u64,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchOrganizeKnowledgeRequest {
    pub request_id: Option<String>,
    pub item_ids: Option<Vec<String>>,
    pub inbox_only: Option<bool>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instruction: Option<String>,
    #[serde(default)]
    pub overwrite_title: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchOrganizeItemFailure {
    pub item_id: String,
    pub title: String,
    pub error_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchOrganizeResult {
    pub request_id: String,
    pub total_requested: u32,
    pub succeeded: Vec<OrganizeItemOutcome>,
    pub failed: Vec<BatchOrganizeItemFailure>,
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardOrganizePreparePayload {
    pub item_id: String,
    pub instruction: Option<String>,
    pub copy_to_clipboard: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardOrganizePackage {
    pub item_id: String,
    pub prompt_text: String,
    pub copied_to_clipboard: bool,
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardOrganizeParsePayload {
    pub item_id: String,
    pub raw_text: Option<String>,
    pub provider_id: Option<String>,
    #[serde(default)]
    pub overwrite_title: Option<bool>,
}

// --- Knowledge Base Event Payloads (V1) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizeProgressStage {
    Preparing,
    CallingProvider,
    ParsingOutput,
    Saving,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeProgressEvent {
    pub request_id: String,
    pub item_id: Option<String>,
    pub stage: OrganizeProgressStage,
    pub progress: u8,
    pub completed_count: u32,
    pub total_count: u32,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeChangeReason {
    Created,
    Updated,
    Deleted,
    Organized,
    Undone,
    BatchUpdated,
    CategoriesChanged,
    TagsChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeChangedEvent {
    pub reason: KnowledgeChangeReason,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropzoneCapturedEvent {
    pub item_id: String,
    pub kind: KnowledgeItemKind,
    pub title: String,
}

// --- In-App Updater DTOs (Online `latest.json` + Offline `.zip`, Ed25519 Signed) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateSourceKind {
    #[default]
    Online,
    OfflineZip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateProgressStage {
    Checking,
    Downloading,
    Verifying,
    Ready,
    Installing,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub available: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub pub_date: Option<String>,
    pub notes: Option<String>,
    pub source: UpdateSourceKind,
    pub download_size_bytes: Option<u64>,
    pub skipped: bool,
    pub checked_at: String,
    pub endpoint_used: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReadyInfo {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub source: UpdateSourceKind,
    pub downloaded_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub request_id: String,
    pub stage: UpdateProgressStage,
    pub progress: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub message: String,
}

// --- Custom Boards & Series Maps DTOs (V1) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardTemplateId {
    Movies,
    Anime,
    Books,
    Games,
    Blank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardViewMode {
    #[default]
    Cards,
    Table,
    Map,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardFieldType {
    Select,
    Counter,
    Rating,
    Multiselect,
    Date,
    Text,
    Textarea,
    Url,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BoardMapDirection {
    #[default]
    #[serde(rename = "LR")]
    Lr,
    #[serde(rename = "TB")]
    Tb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardMapNodeType {
    Item,
    Group,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardMapEdgeType {
    Sequel,
    Prequel,
    Spinoff,
    Order,
    #[default]
    Related,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoardItemSortBy {
    #[default]
    PinnedUpdatedDesc,
    UpdatedDesc,
    CreatedDesc,
    SortOrderAsc,
    TitleAsc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardAiTargetKind {
    Schema,
    Map,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSelectOption {
    pub value: String,
    pub label: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardFieldDef {
    pub id: String,
    pub name: String,
    pub field_type: BoardFieldType,
    #[serde(default)]
    pub options: Vec<BoardSelectOption>,
    #[serde(default)]
    pub is_primary_status: bool,
    #[serde(default)]
    pub is_primary_counter: bool,
    #[serde(default)]
    pub counter_unit: Option<String>,
    #[serde(default)]
    pub counter_max: Option<u32>,
    #[serde(default)]
    pub rating_max: Option<u8>,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default = "default_show_on_card")]
    pub show_on_card: bool,
    #[serde(default)]
    pub sort_order: i32,
}

fn default_show_on_card() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardTemplate {
    pub id: BoardTemplateId,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    pub default_view: BoardViewMode,
    pub fields: Vec<BoardFieldDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    pub template_id: Option<BoardTemplateId>,
    pub default_view: BoardViewMode,
    pub fields: Vec<BoardFieldDef>,
    pub item_count: u32,
    pub map_count: u32,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapViewport {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapSummary {
    pub id: String,
    pub board_id: String,
    pub name: String,
    pub description: String,
    pub direction: BoardMapDirection,
    pub viewport: Option<BoardMapViewport>,
    pub node_count: u32,
    pub edge_count: u32,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardDetail {
    #[serde(flatten)]
    pub summary: BoardSummary,
    pub maps: Vec<BoardMapSummary>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBoardsQuery {
    pub q: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBoardPayload {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub template_id: Option<BoardTemplateId>,
    pub default_view: Option<BoardViewMode>,
    pub fields: Option<Vec<BoardFieldDef>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBoardPayload {
    pub name: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub default_view: Option<BoardViewMode>,
    pub fields: Option<Vec<BoardFieldDef>>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportBoardPayload {
    pub board_id: String,
    pub format: ExportFormat,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardItem {
    pub id: String,
    pub board_id: String,
    pub title: String,
    pub subtitle: String,
    pub summary: String,
    pub cover_media_path: Option<String>,
    pub cover_media_absolute_path: Option<String>,
    pub field_values: HashMap<String, serde_json::Value>,
    pub tags: Vec<String>,
    pub linked_knowledge_ids: Vec<String>,
    pub pinned: bool,
    pub favorite: bool,
    pub sort_order: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListBoardItemsQuery {
    pub board_id: String,
    pub q: Option<String>,
    pub status_value: Option<String>,
    pub tag: Option<String>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub sort: Option<BoardItemSortBy>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardItemListResult {
    pub items: Vec<BoardItem>,
    pub total: u32,
    pub status_counts: HashMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBoardItemPayload {
    pub board_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub summary: Option<String>,
    pub cover_media_path: Option<String>,
    pub field_values: Option<HashMap<String, serde_json::Value>>,
    pub tags: Option<Vec<String>>,
    pub linked_knowledge_ids: Option<Vec<String>>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBoardItemPayload {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub cover_media_path: Option<Option<String>>,
    pub field_values: Option<HashMap<String, serde_json::Value>>,
    pub tags: Option<Vec<String>>,
    pub linked_knowledge_ids: Option<Vec<String>>,
    pub pinned: Option<bool>,
    pub favorite: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchBoardItemFieldPayload {
    pub item_id: String,
    pub field_id: String,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub counter_delta: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkBoardItemKnowledgePayload {
    pub item_id: String,
    pub knowledge_item_id: String,
    pub link: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapNode {
    pub id: String,
    pub map_id: String,
    pub node_type: BoardMapNodeType,
    pub item_id: Option<String>,
    pub parent_group_id: Option<String>,
    pub label: String,
    pub note_text: String,
    pub color: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub z_index: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapEdge {
    pub id: String,
    pub map_id: String,
    pub source_node_id: String,
    pub target_node_id: String,
    pub edge_type: BoardMapEdgeType,
    pub label: String,
    pub animated: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapDetail {
    pub map: BoardMapSummary,
    pub nodes: Vec<BoardMapNode>,
    pub edges: Vec<BoardMapEdge>,
    pub items_by_id: HashMap<String, BoardItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBoardMapPayload {
    pub board_id: String,
    pub name: String,
    pub description: Option<String>,
    pub direction: Option<BoardMapDirection>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBoardMapPayload {
    pub name: Option<String>,
    pub description: Option<String>,
    pub direction: Option<BoardMapDirection>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub viewport: Option<Option<BoardMapViewport>>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertBoardMapNodePayload {
    pub id: Option<String>,
    pub map_id: String,
    pub node_type: BoardMapNodeType,
    pub item_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub parent_group_id: Option<Option<String>>,
    pub label: Option<String>,
    pub note_text: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub color: Option<Option<String>>,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub z_index: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardMapNodeLayoutPatch {
    pub node_id: String,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub parent_group_id: Option<Option<String>>,
    pub z_index: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchUpdateBoardMapLayoutPayload {
    pub map_id: String,
    pub nodes: Vec<BoardMapNodeLayoutPatch>,
    pub viewport: Option<BoardMapViewport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertBoardMapEdgePayload {
    pub id: Option<String>,
    pub map_id: String,
    pub source_node_id: String,
    pub target_node_id: String,
    pub edge_type: BoardMapEdgeType,
    pub label: Option<String>,
    pub animated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBoardMapPngPayload {
    pub map_id: String,
    pub png_base64: String,
    pub output_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBoardMapPngResult {
    pub written_path: String,
    pub size_bytes: u64,
}

// --- Custom Boards AI Generation DTOs ---

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardSampleItem {
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub field_values: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardSchema {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    #[serde(default)]
    pub default_view: BoardViewMode,
    pub fields: Vec<BoardFieldDef>,
    #[serde(default)]
    pub sample_items: Vec<GeneratedBoardSampleItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiGenerateBoardSchemaRequest {
    pub request_id: Option<String>,
    pub prompt: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiGenerateBoardSchemaOutcome {
    pub request_id: String,
    pub schema: GeneratedBoardSchema,
    pub provider_id: String,
    pub provider_kind: ProviderKind,
    pub model_used: String,
    pub elapsed_ms: u64,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardMapGroup {
    pub temp_id: String,
    pub label: String,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardMapItemNode {
    pub temp_id: String,
    #[serde(default)]
    pub existing_item_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub field_values: Option<HashMap<String, serde_json::Value>>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub group_temp_id: Option<String>,
    #[serde(default)]
    pub order_index: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardMapNoteNode {
    pub temp_id: String,
    pub label: String,
    pub note_text: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub group_temp_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardMapEdge {
    pub source_temp_id: String,
    pub target_temp_id: String,
    #[serde(default)]
    pub edge_type: BoardMapEdgeType,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBoardMapDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub direction: BoardMapDirection,
    #[serde(default)]
    pub groups: Vec<GeneratedBoardMapGroup>,
    #[serde(default)]
    pub items: Vec<GeneratedBoardMapItemNode>,
    #[serde(default)]
    pub notes: Vec<GeneratedBoardMapNoteNode>,
    #[serde(default)]
    pub edges: Vec<GeneratedBoardMapEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiGenerateBoardMapRequest {
    pub request_id: Option<String>,
    pub board_id: String,
    pub prompt: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub include_existing_items: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiGenerateBoardMapOutcome {
    pub request_id: String,
    pub board_id: String,
    pub draft: GeneratedBoardMapDraft,
    pub provider_id: String,
    pub provider_kind: ProviderKind,
    pub model_used: String,
    pub elapsed_ms: u64,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBoardAiPreparePayload {
    pub target: BoardAiTargetKind,
    pub board_id: Option<String>,
    pub prompt: String,
    pub copy_to_clipboard: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBoardAiPackage {
    pub target: BoardAiTargetKind,
    pub prompt_text: String,
    pub copied_to_clipboard: bool,
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBoardAiParsePayload {
    pub target: BoardAiTargetKind,
    pub board_id: Option<String>,
    pub raw_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardBoardAiParseResult {
    pub target: BoardAiTargetKind,
    pub schema: Option<GeneratedBoardSchema>,
    pub map_draft: Option<GeneratedBoardMapDraft>,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyGeneratedBoardMapPayload {
    pub board_id: String,
    pub target_map_id: Option<String>,
    pub draft: GeneratedBoardMapDraft,
    pub replace_existing: Option<bool>,
}

// --- Custom Boards Event Payloads ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardChangeReason {
    BoardCreated,
    BoardUpdated,
    BoardDeleted,
    ItemCreated,
    ItemUpdated,
    ItemFieldPatched,
    ItemDeleted,
    MapCreated,
    MapUpdated,
    MapDeleted,
    MapLayoutUpdated,
    MapApplied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardChangedEvent {
    pub reason: BoardChangeReason,
    pub board_id: String,
    pub item_ids: Vec<String>,
    pub map_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardAiProgressStage {
    Preparing,
    CallingProvider,
    ParsingOutput,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardAiProgressEvent {
    pub request_id: String,
    pub target: BoardAiTargetKind,
    pub stage: BoardAiProgressStage,
    pub progress: u8,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_option_distinguishes_missing_null_and_value() {
        let omitted: UpdateSettingsPayload = serde_json::from_str("{}").unwrap();
        assert_eq!(omitted.ffmpeg_custom_path, None);
        assert_eq!(omitted.default_project_id, None);

        let cleared: UpdateSettingsPayload =
            serde_json::from_str(r#"{"ffmpegCustomPath":null,"defaultProjectId":null}"#).unwrap();
        assert_eq!(cleared.ffmpeg_custom_path, Some(None));
        assert_eq!(cleared.default_project_id, Some(None));

        let set: UpdateSettingsPayload = serde_json::from_str(
            r#"{"ffmpegCustomPath":"C:\\ffmpeg\\bin\\ffmpeg.exe","defaultProjectId":"proj-1"}"#,
        )
        .unwrap();
        assert_eq!(
            set.ffmpeg_custom_path,
            Some(Some("C:\\ffmpeg\\bin\\ffmpeg.exe".to_string()))
        );
        assert_eq!(set.default_project_id, Some(Some("proj-1".to_string())));

        let proj_cleared: UpdateProjectPayload =
            serde_json::from_str(r#"{"coverMediaPath":null}"#).unwrap();
        assert_eq!(proj_cleared.cover_media_path, Some(None));

        let proj_omitted: UpdateProjectPayload = serde_json::from_str("{}").unwrap();
        assert_eq!(proj_omitted.cover_media_path, None);

        let ki_cleared: UpdateKnowledgeItemPayload =
            serde_json::from_str(r#"{"categoryId":null,"sourceUrl":null}"#).unwrap();
        assert_eq!(ki_cleared.category_id, Some(None));
        assert_eq!(ki_cleared.source_url, Some(None));

        let ki_omitted: UpdateKnowledgeItemPayload = serde_json::from_str("{}").unwrap();
        assert_eq!(ki_omitted.category_id, None);
        assert_eq!(ki_omitted.source_url, None);

        let upd_cleared: UpdateSettingsPayload = serde_json::from_str(
            r#"{"updateEndpointUrl":null,"skippedUpdateVersion":null}"#,
        )
        .unwrap();
        assert_eq!(upd_cleared.update_endpoint_url, Some(None));
        assert_eq!(upd_cleared.skipped_update_version, Some(None));

        let upd_omitted: UpdateSettingsPayload = serde_json::from_str("{}").unwrap();
        assert_eq!(upd_omitted.update_endpoint_url, None);
        assert_eq!(upd_omitted.skipped_update_version, None);

        let item_cleared: UpdateBoardItemPayload =
            serde_json::from_str(r#"{"coverMediaPath":null}"#).unwrap();
        assert_eq!(item_cleared.cover_media_path, Some(None));

        let node_cleared: BoardMapNodeLayoutPatch =
            serde_json::from_str(r#"{"nodeId":"n1","x":10.0,"y":20.0,"parentGroupId":null}"#)
                .unwrap();
        assert_eq!(node_cleared.parent_group_id, Some(None));
    }
}
