//! Provider trait abstraction and shared execution DTOs for all 6 OrigiCue providers.
//! Object-safe without external `async-trait` dependency via `BoxFuture`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use crate::error::AppResult;
use crate::models::{
    AppSettings, BoardDetail, BoardItem, GeneratedBoardMapDraft, GeneratedBoardSchema,
    KnowledgeItem, MediaKind, OrganizeResult, ProviderCapabilities, ProviderConfig, ProviderKind,
    ProviderModelListResult, ProviderTestResult, ReverseResult, StyleBias,
};
use crate::prompts::ParsedReverseOutput;
use crate::state::CancelToken;

/// Boxed `Send` future for object-safe async provider trait methods.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Resolved local media asset prepared for a provider adapter.
#[derive(Debug, Clone)]
pub struct ProviderMediaAsset {
    pub path: PathBuf,
    pub relative_path: String,
    pub mime_type: String,
    pub label: Option<String>,
}

/// Optional refinement context when iterating on an existing `ReverseResult`.
#[derive(Debug, Clone)]
pub struct RefineContext {
    pub previous: ReverseResult,
    pub instruction: String,
}

/// Normalized execution input passed from the orchestrator into a `ReverseProvider`.
#[derive(Debug, Clone)]
pub struct ProviderReverseInput {
    pub request_id: String,
    pub media_kind: MediaKind,
    pub style_bias: StyleBias,
    pub model: String,
    pub notes: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_sec: Option<f64>,
    pub original_filename: Option<String>,
    /// Image inputs: single image for `MediaKind::Image`, or contact sheet + keyframes for video fallback.
    pub image_assets: Vec<ProviderMediaAsset>,
    /// Indicates that the first image asset is a timestamped video contact sheet.
    pub contact_sheet_used: bool,
    /// Native video asset (populated when `media_kind == Video` and provider `supports_native_video`).
    pub native_video: Option<ProviderMediaAsset>,
    /// Present when running iterative refinement mode (`refine_reverse_analysis`).
    pub refine_context: Option<RefineContext>,
}

/// Core output returned by a `ReverseProvider` before the orchestrator attaches media metadata & timing.
#[derive(Debug, Clone)]
pub struct ProviderRawOutput {
    pub parsed: ParsedReverseOutput,
    pub model_used: String,
    pub notice: Option<String>,
}

/// Normalized execution input for manually-triggered AI knowledge organization.
#[derive(Debug, Clone)]
pub struct ProviderOrganizeInput {
    pub request_id: String,
    pub item: KnowledgeItem,
    pub existing_categories: Vec<String>,
    pub existing_tags: Vec<String>,
    pub model: String,
    pub instruction: Option<String>,
    /// When `true`, allows generating a fresh title even if the item already has a non-empty user title.
    pub overwrite_title: bool,
    /// Local image attachments (sent only when the target provider `supports_image`).
    pub image_assets: Vec<ProviderMediaAsset>,
}

/// Core output returned by `ReverseProvider::organize`.
#[derive(Debug, Clone)]
pub struct ProviderOrganizeOutput {
    pub result: OrganizeResult,
    pub model_used: String,
    pub notice: Option<String>,
}

/// Normalized execution input for manually-triggered AI DIY Board Schema generation.
#[derive(Debug, Clone)]
pub struct ProviderBoardSchemaInput {
    pub request_id: String,
    pub prompt: String,
    pub model: String,
}

/// Core output returned by `ReverseProvider::generate_board_schema`.
#[derive(Debug, Clone)]
pub struct ProviderBoardSchemaOutput {
    pub schema: GeneratedBoardSchema,
    pub model_used: String,
    pub notice: Option<String>,
}

/// Normalized execution input for manually-triggered AI Series Map Draft generation.
#[derive(Debug, Clone)]
pub struct ProviderBoardMapInput {
    pub request_id: String,
    pub board: BoardDetail,
    pub existing_items: Vec<BoardItem>,
    pub prompt: String,
    pub model: String,
}

/// Core output returned by `ReverseProvider::generate_board_map`.
#[derive(Debug, Clone)]
pub struct ProviderBoardMapOutput {
    pub draft: GeneratedBoardMapDraft,
    pub model_used: String,
    pub notice: Option<String>,
}

/// Per-call runtime context (config, decrypted runtime API key, settings snapshot, cancellation token).
#[derive(Debug, Clone)]
pub struct ProviderCallContext {
    pub config: ProviderConfig,
    pub api_key: Option<String>,
    pub settings: AppSettings,
    pub cancel: CancelToken,
}

impl ProviderCallContext {
    /// Returns trimmed non-empty API key if present.
    pub fn trimmed_api_key(&self) -> Option<&str> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
    }

    /// Returns a slice of secret strings that must be redacted from logs and errors.
    pub fn secrets_to_redact(&self) -> Vec<&str> {
        let mut list = Vec::new();
        if let Some(key) = self.trimmed_api_key() {
            list.push(key);
        }
        list
    }
}

/// Unified asynchronous interface implemented by all 6 OrigiCue provider adapters.
pub trait ReverseProvider: Send + Sync {
    fn kind(&self) -> ProviderKind;

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::for_kind(self.kind())
    }

    /// Executes multimodal reverse prompting or iterative refinement.
    fn reverse<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>>;

    /// Executes manually-triggered AI organization of a personal knowledge item.
    fn organize<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderOrganizeInput,
    ) -> BoxFuture<'a, AppResult<ProviderOrganizeOutput>>;

    /// Executes manually-triggered AI DIY Board schema generation (preview only, no DB write).
    fn generate_board_schema<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardSchemaInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardSchemaOutput>>;

    /// Executes manually-triggered AI Series Map draft generation (preview only, no DB write).
    fn generate_board_map<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardMapInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardMapOutput>>;

    /// Tests provider reachability, authentication, and model availability.
    fn test_connection<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        model_override: Option<&'a str>,
    ) -> BoxFuture<'a, AppResult<ProviderTestResult>>;

    /// Lists available models (remotely when supported, or curated local presets otherwise).
    fn list_models<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
    ) -> BoxFuture<'a, AppResult<ProviderModelListResult>>;
}
