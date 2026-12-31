//! Direct REST adapter for Google Gemini Interactions API (`/v1/interactions`)
//! and Gemini Files API (`/upload/v1beta/files`, `/v1beta/{file_name}`).
//!
//! Strictly adheres to `gemini-api-dev/SKILL.md`:
//! - Default model: `gemini-4-hydrogen` (`DEFAULT_GEMINI_MODEL`).
//! - Blocks & auto-substitutes deprecated models (`gemini-1.5-*`, `gemini-2.0-*`, `gemini-2.5-*`, `gemini-4-argon`, etc.).
//! - Uses `POST {base_url}/v1/interactions` with `x-goog-api-key` header (NEVER `?key=` in URLs) and `Api-Revision: 2026-05-20`.
//! - Uses `response_format: { type: "text", mime_type: "application/json", schema }` and `generation_config: { thinking_level: "low" }`
//!   (omits deprecated `temperature` / `top_p` / `top_k` / `thinking_budget`).
//! - Supports inline base64 images & small native videos (`<= inline_limit_bytes`) as well as
//!   resumable Files API upload + `ACTIVE` status polling + guaranteed best-effort `DELETE` cleanup for large videos/images.
//! - Supports custom `base_url` and configurable `inline_limit_bytes` so QA can run full `wiremock` integration tests.

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};

use crate::error::{sanitize_with_secrets, AppError, AppResult};
use crate::models::{
    MediaKind, ProviderKind, ProviderModelListResult, ProviderTestResult, DEFAULT_GEMINI_MODEL,
};
use crate::prompts::{
    board_map_output_json_schema, board_schema_output_json_schema,
    build_board_map_system_instruction, build_board_map_user_prompt,
    build_board_schema_system_instruction, build_board_schema_user_prompt,
    build_organize_system_instruction, build_organize_user_prompt,
    build_refine_system_instruction, build_refine_user_prompt, build_system_instruction,
    build_user_prompt_detailed, organize_output_json_schema, reverse_output_json_schema,
};
use crate::providers::http::{
    build_http_client, map_http_status_error, normalize_base_url, read_file_as_base64,
    send_text_with_retry, sleep_with_cancel, DEFAULT_MAX_RETRIES,
};
use crate::providers::parser::{
    parse_board_map_output, parse_board_schema_output, parse_organize_output, parse_reverse_output,
};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};
use crate::state::CancelToken;

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com";
pub const GEMINI_API_REVISION: &str = "2026-05-20";
pub const DEFAULT_INLINE_MEDIA_MAX_BYTES: u64 = 12 * 1024 * 1024; // 12 MB raw (~16 MB Base64)
const FILE_POLL_INTERVAL_MS: u64 = 1_500;
const FILE_POLL_MAX_WAIT_SECS: u64 = 120;

/// Current curated Gemini multimodal models (zero deprecated 1.5/2.0/2.5 models).
pub const CURATED_GEMINI_MODELS: &[&str] = &[
    "gemini-4-hydrogen",
    "gemini-helium",
    "gemini-4-neon",
    "gemini-4-carbon",
    "gemini-3.5-flash-lite",
    "gemini-3.1-flash-lite",
];

#[derive(Debug, Clone)]
pub struct GeminiProvider {
    inline_limit_bytes: u64,
    poll_interval: Duration,
}

impl Default for GeminiProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl GeminiProvider {
    pub fn new() -> Self {
        Self {
            inline_limit_bytes: DEFAULT_INLINE_MEDIA_MAX_BYTES,
            poll_interval: Duration::from_millis(FILE_POLL_INTERVAL_MS),
        }
    }

    /// Creates a `GeminiProvider` with custom inline-size threshold and poll interval
    /// (useful for `wiremock` tests verifying Files API resumable upload & ACTIVE polling with small files).
    pub fn with_test_tuning(inline_limit_bytes: u64, poll_interval: Duration) -> Self {
        Self {
            inline_limit_bytes,
            poll_interval,
        }
    }
}

/// Sanitizes a Gemini model identifier, blocking shut-down / deprecated legacy models
/// (`gemini-1.5-*`, `gemini-2.0-*`, `gemini-2.5-*`, `gemini-3-pro-preview*`, `gemini-3.5-flash`,
/// `gemini-3.7-flash*`, `gemini-4-argon*`) and substituting `DEFAULT_GEMINI_MODEL`.
pub fn sanitize_gemini_model(candidate: &str) -> (String, Option<String>) {
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        return (DEFAULT_GEMINI_MODEL.to_string(), None);
    }

    let normalized = trimmed
        .strip_prefix("models/")
        .or_else(|| trimmed.strip_prefix("MODELS/"))
        .unwrap_or(trimmed);

    if is_deprecated_gemini_model(normalized) {
        return (
            DEFAULT_GEMINI_MODEL.to_string(),
            Some(normalized.to_string()),
        );
    }

    (normalized.to_string(), None)
}

pub fn is_deprecated_gemini_model(model: &str) -> bool {
    static DEPRECATED_RE: OnceLock<Regex> = OnceLock::new();
    let re = DEPRECATED_RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(?:gemini-1\.5|gemini-2\.0|gemini-2\.5|gemini-3-pro-preview|gemini-3\.7-flash|gemini-4-argon)(?:-|$)|(?i)^gemini-3\.5-flash$",
        )
        .expect("valid deprecated gemini model regex")
    });
    re.is_match(model.trim())
}

fn normalize_gemini_video_mime(mime: &str) -> String {
    let lower = mime.trim().to_ascii_lowercase();
    if lower == "video/quicktime" {
        "video/mov".to_string()
    } else if lower == "video/webm" {
        "video/webm".to_string()
    } else if lower.starts_with("video/") {
        lower
    } else {
        "video/mp4".to_string()
    }
}

fn resolve_base_url(ctx: &ProviderCallContext) -> String {
    normalize_base_url(ctx.config.base_url.as_deref(), DEFAULT_GEMINI_BASE_URL)
}

fn require_api_key(ctx: &ProviderCallContext) -> AppResult<&str> {
    ctx.trimmed_api_key().ok_or_else(|| {
        AppError::provider_not_configured(
            "Google Gemini 尚未配置 API Key，请前往「设置」填入 Gemini API Key 后重试。",
        )
    })
}

fn is_googleapis_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    lower == "googleapis.com" || lower.ends_with(".googleapis.com")
}

/// Validates that the `x-goog-upload-url` returned by Gemini Files API Step 1 uses an allowed
/// scheme (`http`/`https`), embeds no credentials, does not downgrade HTTPS to HTTP, and stays
/// strictly same-origin with `base_url` (or targets `https://*.googleapis.com` when `base_url`
/// itself is an official `https://*.googleapis.com` endpoint). Prevents SSRF and API key leakage.
pub fn validate_gemini_upload_url(upload_url: &str, base_url: &str) -> AppResult<()> {
    let upload = reqwest::Url::parse(upload_url.trim()).map_err(|_| {
        AppError::provider_network("Gemini Files API 返回了非法的上传地址，已拒绝继续上传。")
    })?;
    let base = reqwest::Url::parse(base_url.trim()).map_err(|_| {
        AppError::provider_network("Gemini Base URL 格式无效，请检查 Provider 配置。")
    })?;

    let upload_scheme = upload.scheme();
    let base_scheme = base.scheme();
    if !matches!(upload_scheme, "http" | "https") {
        return Err(AppError::provider_network(
            "安全策略仅允许 http/https 协议的 Gemini 上传地址，已拦截该请求。",
        ));
    }
    if base_scheme == "https" && upload_scheme != "https" {
        return Err(AppError::provider_network(
            "检测到上传地址从 HTTPS 降级为不安全协议，出于安全策略已拦截该请求。",
        ));
    }
    if !upload.username().is_empty() || upload.password().is_some() {
        return Err(AppError::provider_network(
            "安全策略禁止上传地址包含内嵌凭据，已拦截该请求。",
        ));
    }

    let upload_host = upload
        .host_str()
        .map(str::to_ascii_lowercase)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| {
            AppError::provider_network("Gemini 上传地址缺少有效主机名，已拒绝继续上传。")
        })?;
    let base_host = base
        .host_str()
        .map(str::to_ascii_lowercase)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| {
            AppError::provider_network("Gemini Base URL 缺少有效主机名，请检查 Provider 配置。")
        })?;

    let same_origin = upload_scheme == base_scheme
        && upload_host == base_host
        && upload.port_or_known_default() == base.port_or_known_default();

    let trusted_googleapis = base_scheme == "https"
        && upload_scheme == "https"
        && is_googleapis_host(&base_host)
        && is_googleapis_host(&upload_host)
        && upload.port_or_known_default() == Some(443);

    if !same_origin && !trusted_googleapis {
        return Err(AppError::provider_network(
            "检测到跨源的 Gemini 文件上传地址，出于安全策略已拦截该请求以防止 API Key 外泄。",
        ));
    }

    Ok(())
}

struct UploadedGeminiFile {
    uri: String,
    mime_type: String,
}

/// Uploads a local file via Gemini Files API resumable upload protocol, then polls
/// `GET {base_url}/v1beta/{file.name}` until `state == "ACTIVE"`.
#[allow(clippy::too_many_arguments)]
async fn upload_file_resumable_and_wait(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    file_path: &Path,
    mime_type: &str,
    cancel: &CancelToken,
    poll_interval: Duration,
    secrets: &[&str],
    uploaded_names_for_cleanup: &mut Vec<String>,
) -> AppResult<UploadedGeminiFile> {
    let bytes = tokio::fs::read(file_path).await.map_err(|err| {
        AppError::storage("读取待上传的本地媒体文件失败，请确认文件仍然存在。")
            .with_details(err.to_string())
    })?;
    let num_bytes = bytes.len();
    let display_name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("origicue-media");

    // Step 1: Initiate resumable upload session
    let start_url = format!("{base_url}/upload/v1beta/files");
    let start_body = json!({
        "file": {
            "display_name": display_name
        }
    });

    let start_resp = send_text_with_retry(
        || {
            client
                .post(&start_url)
                .header("x-goog-api-key", api_key)
                .header("X-Goog-Upload-Protocol", "resumable")
                .header("X-Goog-Upload-Command", "start")
                .header("X-Goog-Upload-Header-Content-Length", num_bytes.to_string())
                .header("X-Goog-Upload-Header-Content-Type", mime_type)
                .header("Content-Type", "application/json")
                .json(&start_body)
        },
        cancel,
        DEFAULT_MAX_RETRIES,
        secrets,
        "Gemini Files API",
    )
    .await?;

    if !start_resp.status.is_success() {
        return Err(map_http_status_error(
            start_resp.status,
            &start_resp.body,
            "Gemini Files API",
            secrets,
        ));
    }

    let upload_url = start_resp
        .headers
        .get("x-goog-upload-url")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::provider_network("Gemini Files API 初始化上传未返回 x-goog-upload-url。")
                .with_redacted_secrets(secrets)
        })?
        .to_string();

    // Security check: enforce same-origin (or *.googleapis.com HTTPS) before sending x-goog-api-key
    validate_gemini_upload_url(&upload_url, base_url)
        .map_err(|err| err.with_redacted_secrets(secrets))?;

    // Step 2: Upload raw bytes and finalize
    let upload_resp = send_text_with_retry(
        || {
            client
                .post(&upload_url)
                .header("x-goog-api-key", api_key)
                .header("Content-Length", num_bytes.to_string())
                .header("X-Goog-Upload-Offset", "0")
                .header("X-Goog-Upload-Command", "upload, finalize")
                .body(bytes.clone())
        },
        cancel,
        1,
        secrets,
        "Gemini Files API",
    )
    .await?;

    if !upload_resp.status.is_success() {
        return Err(map_http_status_error(
            upload_resp.status,
            &upload_resp.body,
            "Gemini Files API",
            secrets,
        ));
    }

    let upload_json: Value = serde_json::from_str(&upload_resp.body).map_err(|err| {
        AppError::provider_response_invalid("Gemini Files API 上传响应不是有效 JSON。")
            .with_details(err.to_string())
            .with_redacted_secrets(secrets)
    })?;

    let file_obj = upload_json.get("file").unwrap_or(&upload_json);
    let file_name = file_obj
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::provider_response_invalid("Gemini Files API 上传成功但缺少 file.name。")
                .with_redacted_secrets(secrets)
        })?
        .to_string();

    uploaded_names_for_cleanup.push(file_name.clone());

    let mut uri = file_obj
        .get("uri")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let mut final_mime = file_obj
        .get("mimeType")
        .or_else(|| file_obj.get("mime_type"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(mime_type)
        .to_string();
    let mut state = file_obj
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("ACTIVE")
        .to_ascii_uppercase();

    if state == "FAILED" {
        return Err(AppError::media_failed(
            "Gemini 远端媒体上传后预处理失败，请更换视频编码或压缩后重试。",
        ));
    }

    // Step 3: Poll until ACTIVE if currently PROCESSING
    if state != "ACTIVE" {
        let normalized_name = file_name.trim_start_matches('/');
        let poll_url = format!("{base_url}/v1beta/{normalized_name}");
        let deadline = Instant::now() + Duration::from_secs(FILE_POLL_MAX_WAIT_SECS);

        while state != "ACTIVE" {
            if Instant::now() >= deadline {
                return Err(AppError::provider_timeout(
                    "Gemini 远端视频预处理超时，请缩短视频时长或稍后重试。",
                ));
            }
            sleep_with_cancel(poll_interval, cancel).await?;

            let poll_resp = send_text_with_retry(
                || client.get(&poll_url).header("x-goog-api-key", api_key),
                cancel,
                1,
                secrets,
                "Gemini Files API",
            )
            .await?;

            if !poll_resp.status.is_success() {
                return Err(map_http_status_error(
                    poll_resp.status,
                    &poll_resp.body,
                    "Gemini Files API",
                    secrets,
                ));
            }

            let poll_json: Value = serde_json::from_str(&poll_resp.body).map_err(|err| {
                AppError::provider_response_invalid("Gemini Files API 状态轮询返回无效 JSON。")
                    .with_details(err.to_string())
                    .with_redacted_secrets(secrets)
            })?;
            let poll_file = poll_json.get("file").unwrap_or(&poll_json);

            state = poll_file
                .get("state")
                .and_then(|v| v.as_str())
                .unwrap_or("PROCESSING")
                .to_ascii_uppercase();

            if let Some(u) = poll_file
                .get("uri")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                uri = u.to_string();
            }
            if let Some(m) = poll_file
                .get("mimeType")
                .or_else(|| poll_file.get("mime_type"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                final_mime = m.to_string();
            }

            if state == "FAILED" {
                return Err(AppError::media_failed(
                    "Gemini 远端媒体处理失败（状态 FAILED），请更换编码或素材后重试。",
                ));
            }
        }
    }

    if uri.is_empty() {
        return Err(AppError::provider_response_invalid(
            "Gemini 远端文件已就绪但缺少有效 file.uri。",
        ));
    }

    Ok(UploadedGeminiFile {
        uri,
        mime_type: final_mime,
    })
}

async fn cleanup_uploaded_files(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    file_names: &[String],
    secrets: &[&str],
) {
    for name in file_names {
        let normalized = name.trim_start_matches('/');
        let delete_url = format!("{base_url}/v1beta/{normalized}");
        let res = client
            .delete(&delete_url)
            .header("x-goog-api-key", api_key)
            .timeout(Duration::from_secs(10))
            .send()
            .await;
        if let Err(err) = res {
            tracing::warn!(
                error = %sanitize_with_secrets(&err.to_string(), secrets),
                "Best-effort Gemini Files API cleanup failed"
            );
        }
    }
}

/// Extracts model output text from a Gemini Interactions API response (`output_text` or `steps[]`).
pub fn extract_interaction_output_text(body: &str, secrets: &[&str]) -> AppResult<String> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("Gemini Interactions API 返回了无法解析的响应体。")
            .with_details(err.to_string())
            .with_raw_output(body)
            .with_redacted_secrets(secrets)
    })?;

    if let Some(status) = json.get("status").and_then(|v| v.as_str()) {
        if status != "completed" {
            let reason = match status {
                "failed" => "模型执行失败",
                "cancelled" => "分析任务已取消",
                "incomplete" => "模型输出未完整结束",
                "budget_exceeded" => "模型推理或输出预算超限",
                "requires_continuation" => "输出过长已提前截断",
                other => other,
            };
            return Err(AppError::provider_response_invalid(format!(
                "Gemini 分析任务未能完整完成（{}），请重试。",
                reason
            ))
            .with_raw_output(body)
            .with_redacted_secrets(secrets));
        }
    }

    if let Some(output_text) = json
        .get("output_text")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(output_text.to_string());
    }

    let mut chunks: Vec<&str> = Vec::new();
    if let Some(steps) = json.get("steps").and_then(|v| v.as_array()) {
        for step in steps {
            if step.get("type").and_then(|v| v.as_str()) != Some("model_output") {
                continue;
            }
            if let Some(content) = step.get("content").and_then(|v| v.as_array()) {
                for part in content {
                    if part.get("type").and_then(|v| v.as_str()) == Some("text") {
                        if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
                            chunks.push(t);
                        }
                    }
                }
            }
        }
    }

    let joined = chunks.concat().trim().to_string();
    if joined.is_empty() {
        return Err(
            AppError::provider_response_invalid("Gemini 未返回有效的文本结果，请重试或更换素材。")
                .with_raw_output(body)
                .with_redacted_secrets(secrets),
        );
    }

    Ok(joined)
}

fn parse_gemini_models_list(body: &str, secrets: &[&str]) -> AppResult<Vec<String>> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("拉取 Gemini 模型列表失败：远端返回非合法 JSON。")
            .with_details(err.to_string())
            .with_redacted_secrets(secrets)
    })?;

    let mut models: Vec<String> = Vec::new();
    if let Some(arr) = json.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(raw_name) = item.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let id = raw_name
                .strip_prefix("models/")
                .unwrap_or(raw_name)
                .trim();
            if id.is_empty() {
                continue;
            }
            let lower = id.to_ascii_lowercase();
            // Filter strictly to current multimodal Gemini text/vision models
            if !lower.starts_with("gemini-")
                || is_deprecated_gemini_model(id)
                || lower.contains("embedding")
                || lower.contains("tts")
                || lower.contains("transcribe")
                || lower.contains("live")
                || lower.contains("decision")
                || lower.contains("nano-banana")
                || lower.contains("omni")
                || lower.contains("-image")
            {
                continue;
            }
            if !models.iter().any(|m| m == id) {
                models.push(id.to_string());
            }
        }
    }

    Ok(models)
}

impl ReverseProvider for GeminiProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Gemini
    }

    fn reverse<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>> {
        Box::pin(async move {
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let requested_model = if input.model.trim().is_empty() {
                ctx.config.default_model.as_str()
            } else {
                input.model.as_str()
            };
            let (model, substituted_from) = sanitize_gemini_model(requested_model);

            let mut notices: Vec<String> = Vec::new();
            if let Some(old_model) = substituted_from {
                notices.push(format!(
                    "检测到旧版/已弃用模型「{}」，已自动替换为当前推荐模型「{}」。",
                    old_model, model
                ));
            }

            let client = build_http_client(ctx.config.timeout_sec.max(120))?;
            let mut uploaded_remote_names: Vec<String> = Vec::new();

            let execution_result: AppResult<ProviderRawOutput> = async {
                let mut input_blocks: Vec<Value> = Vec::new();

                let (system_instruction, user_prompt) = if let Some(refine) = &input.refine_context
                {
                    // Optional small visual grounding image for refinement
                    if let Some(first_img) = input.image_assets.first() {
                        if let Ok(meta) = tokio::fs::metadata(&first_img.path).await {
                            if meta.len() <= self.inline_limit_bytes {
                                if let Ok((b64, _)) = read_file_as_base64(&first_img.path).await {
                                    input_blocks.push(json!({
                                        "type": "image",
                                        "data": b64,
                                        "mime_type": first_img.mime_type,
                                    }));
                                }
                            }
                        }
                    }
                    (
                        build_refine_system_instruction(input.media_kind, input.style_bias, false),
                        build_refine_user_prompt(&refine.previous, &refine.instruction),
                    )
                } else {
                    let mut used_keyframes_only = false;
                    match input.media_kind {
                        MediaKind::Image => {
                            let img = input.image_assets.first().ok_or_else(|| {
                                AppError::validation("缺少可供 Gemini 分析的图片文件。")
                            })?;
                            let meta = tokio::fs::metadata(&img.path).await.map_err(|err| {
                                AppError::storage("无法读取图片文件元信息。")
                                    .with_details(err.to_string())
                            })?;
                            if meta.len() <= self.inline_limit_bytes {
                                let (b64, _) = read_file_as_base64(&img.path).await?;
                                input_blocks.push(json!({
                                    "type": "image",
                                    "data": b64,
                                    "mime_type": img.mime_type,
                                }));
                            } else {
                                let uploaded = upload_file_resumable_and_wait(
                                    &client,
                                    &base_url,
                                    api_key,
                                    &img.path,
                                    &img.mime_type,
                                    &ctx.cancel,
                                    self.poll_interval,
                                    &secrets,
                                    &mut uploaded_remote_names,
                                )
                                .await?;
                                input_blocks.push(json!({
                                    "type": "image",
                                    "uri": uploaded.uri,
                                    "mime_type": uploaded.mime_type,
                                }));
                            }
                        }
                        MediaKind::Video => {
                            if let Some(video_asset) = &input.native_video {
                                let video_mime =
                                    normalize_gemini_video_mime(&video_asset.mime_type);
                                let meta = tokio::fs::metadata(&video_asset.path)
                                    .await
                                    .map_err(|err| {
                                        AppError::storage("无法读取视频文件元信息。")
                                            .with_details(err.to_string())
                                    })?;
                                if meta.len() <= self.inline_limit_bytes {
                                    let (b64, _) = read_file_as_base64(&video_asset.path).await?;
                                    input_blocks.push(json!({
                                        "type": "video",
                                        "data": b64,
                                        "mime_type": video_mime,
                                    }));
                                } else {
                                    let uploaded = upload_file_resumable_and_wait(
                                        &client,
                                        &base_url,
                                        api_key,
                                        &video_asset.path,
                                        &video_mime,
                                        &ctx.cancel,
                                        self.poll_interval,
                                        &secrets,
                                        &mut uploaded_remote_names,
                                    )
                                    .await?;
                                    input_blocks.push(json!({
                                        "type": "video",
                                        "uri": uploaded.uri,
                                        "mime_type": normalize_gemini_video_mime(&uploaded.mime_type),
                                    }));
                                }
                            } else if !input.image_assets.is_empty() {
                                used_keyframes_only = true;
                                for frame in input.image_assets.iter().take(6) {
                                    if ctx.cancel.is_cancelled() {
                                        return Err(AppError::cancelled());
                                    }
                                    let (b64, _) = read_file_as_base64(&frame.path).await?;
                                    input_blocks.push(json!({
                                        "type": "image",
                                        "data": b64,
                                        "mime_type": frame.mime_type,
                                    }));
                                }
                            } else {
                                return Err(AppError::validation(
                                    "缺少可供 Gemini 分析的视频或关键帧素材。",
                                ));
                            }
                        }
                    }

                    let kf_count = if used_keyframes_only {
                        input.image_assets.len()
                    } else {
                        0
                    };
                    (
                        build_system_instruction(input.media_kind, input.style_bias),
                        build_user_prompt_detailed(
                            input.media_kind,
                            input.style_bias,
                            input.notes.as_deref(),
                            input.width,
                            input.height,
                            input.duration_sec,
                            kf_count,
                            used_keyframes_only && input.contact_sheet_used,
                        ),
                    )
                };

                // Prepend user text instruction before media blocks
                input_blocks.insert(
                    0,
                    json!({
                        "type": "text",
                        "text": user_prompt,
                    }),
                );

                let endpoint = format!("{base_url}/v1/interactions");
                let body = json!({
                    "model": model,
                    "system_instruction": system_instruction,
                    "input": input_blocks,
                    "store": false,
                    "automatic_continuation": false,
                    "generation_config": {
                        "thinking_level": "low"
                    },
                    "response_format": {
                        "type": "text",
                        "mime_type": "application/json",
                        "schema": reverse_output_json_schema()
                    }
                });

                let resp = send_text_with_retry(
                    || {
                        client
                            .post(&endpoint)
                            .header("x-goog-api-key", api_key)
                            .header("Api-Revision", GEMINI_API_REVISION)
                            .header("Content-Type", "application/json")
                            .json(&body)
                    },
                    &ctx.cancel,
                    DEFAULT_MAX_RETRIES,
                    &secrets,
                    "Google Gemini",
                )
                .await?;

                if !resp.status.is_success() {
                    return Err(map_http_status_error(
                        resp.status,
                        &resp.body,
                        "Google Gemini",
                        &secrets,
                    ));
                }

                let raw_text = extract_interaction_output_text(&resp.body, &secrets)?;
                let parsed = parse_reverse_output(&raw_text)
                    .map_err(|err| err.with_redacted_secrets(&secrets))?;

                Ok(ProviderRawOutput {
                    parsed,
                    model_used: model,
                    notice: if notices.is_empty() {
                        None
                    } else {
                        Some(notices.join(" "))
                    },
                })
            }
            .await;

            // Guaranteed best-effort remote file cleanup even when inference fails or is cancelled
            if !uploaded_remote_names.is_empty() {
                cleanup_uploaded_files(
                    &client,
                    &base_url,
                    api_key,
                    &uploaded_remote_names,
                    &secrets,
                )
                .await;
            }

            execution_result
        })
    }

    fn organize<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderOrganizeInput,
    ) -> BoxFuture<'a, AppResult<ProviderOrganizeOutput>> {
        Box::pin(async move {
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let requested_model = if input.model.trim().is_empty() {
                ctx.config.default_model.as_str()
            } else {
                input.model.as_str()
            };
            let (model, substituted_from) = sanitize_gemini_model(requested_model);

            let notice = substituted_from.map(|old_model| {
                format!(
                    "检测到旧版/已弃用模型「{}」，已自动替换为当前推荐模型「{}」。",
                    old_model, model
                )
            });

            let client = build_http_client(ctx.config.timeout_sec.max(60))?;
            let system_instruction = build_organize_system_instruction(
                &input.existing_categories,
                &input.existing_tags,
                false,
            );
            let user_text = build_organize_user_prompt(
                &input.item,
                &input.existing_categories,
                &input.existing_tags,
                input.instruction.as_deref(),
                input.image_assets.len(),
            );

            let mut input_blocks: Vec<Value> = vec![json!({
                "type": "text",
                "text": user_text,
            })];

            // Attach up to 4 inline images (<= inline_limit_bytes) when present
            for asset in input.image_assets.iter().take(4) {
                if ctx.cancel.is_cancelled() {
                    return Err(AppError::cancelled());
                }
                if let Ok(meta) = tokio::fs::metadata(&asset.path).await {
                    if meta.len() <= self.inline_limit_bytes {
                        if let Ok((b64, _)) = read_file_as_base64(&asset.path).await {
                            input_blocks.push(json!({
                                "type": "image",
                                "data": b64,
                                "mime_type": asset.mime_type,
                            }));
                        }
                    }
                }
            }

            let endpoint = format!("{base_url}/v1/interactions");
            let body = json!({
                "model": model,
                "system_instruction": system_instruction,
                "input": input_blocks,
                "store": false,
                "automatic_continuation": false,
                "generation_config": {
                    "thinking_level": "low"
                },
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json",
                    "schema": organize_output_json_schema(&input.existing_categories)
                }
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-goog-api-key", api_key)
                        .header("Api-Revision", GEMINI_API_REVISION)
                        .header("Content-Type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Google Gemini",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Google Gemini",
                    &secrets,
                ));
            }

            let raw_text = extract_interaction_output_text(&resp.body, &secrets)?;
            let result = parse_organize_output(
                &raw_text,
                &input.existing_categories,
                &input.existing_tags,
                input.item.kind,
            )
            .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderOrganizeOutput {
                result,
                model_used: model,
                notice,
            })
        })
    }

    fn generate_board_schema<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardSchemaInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardSchemaOutput>> {
        Box::pin(async move {
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let requested_model = if input.model.trim().is_empty() {
                ctx.config.default_model.as_str()
            } else {
                input.model.as_str()
            };
            let (model, substituted_from) = sanitize_gemini_model(requested_model);
            let notice = substituted_from.map(|old_model| {
                format!(
                    "检测到旧版/已弃用模型「{}」，已自动替换为当前推荐模型「{}」。",
                    old_model, model
                )
            });

            let client = build_http_client(ctx.config.timeout_sec.max(60))?;
            let system_instruction = build_board_schema_system_instruction(false);
            let user_text = build_board_schema_user_prompt(&input.prompt);

            let endpoint = format!("{base_url}/v1/interactions");
            let body = json!({
                "model": model,
                "system_instruction": system_instruction,
                "input": [{ "type": "text", "text": user_text }],
                "store": false,
                "automatic_continuation": false,
                "generation_config": {
                    "thinking_level": "low"
                },
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json",
                    "schema": board_schema_output_json_schema()
                }
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-goog-api-key", api_key)
                        .header("Api-Revision", GEMINI_API_REVISION)
                        .header("Content-Type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Google Gemini",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Google Gemini",
                    &secrets,
                ));
            }

            let raw_text = extract_interaction_output_text(&resp.body, &secrets)?;
            let schema = parse_board_schema_output(&raw_text)
                .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderBoardSchemaOutput {
                schema,
                model_used: model,
                notice,
            })
        })
    }

    fn generate_board_map<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderBoardMapInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardMapOutput>> {
        Box::pin(async move {
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let requested_model = if input.model.trim().is_empty() {
                ctx.config.default_model.as_str()
            } else {
                input.model.as_str()
            };
            let (model, substituted_from) = sanitize_gemini_model(requested_model);
            let notice = substituted_from.map(|old_model| {
                format!(
                    "检测到旧版/已弃用模型「{}」，已自动替换为当前推荐模型「{}」。",
                    old_model, model
                )
            });

            let client = build_http_client(ctx.config.timeout_sec.max(60))?;
            let system_instruction = build_board_map_system_instruction(false);
            let user_text = build_board_map_user_prompt(
                &input.board,
                &input.existing_items,
                &input.prompt,
            );

            let endpoint = format!("{base_url}/v1/interactions");
            let body = json!({
                "model": model,
                "system_instruction": system_instruction,
                "input": [{ "type": "text", "text": user_text }],
                "store": false,
                "automatic_continuation": false,
                "generation_config": {
                    "thinking_level": "low"
                },
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json",
                    "schema": board_map_output_json_schema()
                }
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-goog-api-key", api_key)
                        .header("Api-Revision", GEMINI_API_REVISION)
                        .header("Content-Type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Google Gemini",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Google Gemini",
                    &secrets,
                ));
            }

            let raw_text = extract_interaction_output_text(&resp.body, &secrets)?;
            let draft = parse_board_map_output(
                &raw_text,
                &input.existing_items,
                &input.board.summary.fields,
            )
            .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderBoardMapOutput {
                draft,
                model_used: model,
                notice,
            })
        })
    }

    fn test_connection<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        model_override: Option<&'a str>,
    ) -> BoxFuture<'a, AppResult<ProviderTestResult>> {
        Box::pin(async move {
            let started = Instant::now();
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let raw_model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ctx.config.default_model);
            let (model, substituted_from) = sanitize_gemini_model(raw_model);

            let client = build_http_client(ctx.config.timeout_sec.min(30))?;
            let endpoint = format!("{base_url}/v1beta/models");

            let resp = send_text_with_retry(
                || client.get(&endpoint).header("x-goog-api-key", api_key),
                &ctx.cancel,
                1,
                &secrets,
                "Google Gemini",
            )
            .await?;

            let latency_ms = started.elapsed().as_millis() as u64;
            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Google Gemini",
                    &secrets,
                ));
            }

            let models = parse_gemini_models_list(&resp.body, &secrets)?;
            let mut msg = format!("Google Gemini 连接成功，默认模型「{}」就绪。", model);
            if let Some(old) = substituted_from {
                msg.push_str(&format!("（已自动替换已弃用模型 {}）", old));
            }

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::Gemini,
                model,
                ok: true,
                latency_ms,
                message: msg,
                details: if models.is_empty() {
                    None
                } else {
                    Some(format!(
                        "可用当前代际模型：{}",
                        models.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
                    ))
                },
            })
        })
    }

    fn list_models<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
    ) -> BoxFuture<'a, AppResult<ProviderModelListResult>> {
        Box::pin(async move {
            let api_key = require_api_key(ctx)?;
            let base_url = resolve_base_url(ctx);
            let secrets = ctx.secrets_to_redact();

            let client = build_http_client(ctx.config.timeout_sec.min(30))?;
            let endpoint = format!("{base_url}/v1beta/models");

            let resp = send_text_with_retry(
                || client.get(&endpoint).header("x-goog-api-key", api_key),
                &ctx.cancel,
                1,
                &secrets,
                "Google Gemini",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Google Gemini",
                    &secrets,
                ));
            }

            let mut models = parse_gemini_models_list(&resp.body, &secrets)?;
            let mut notice = Some(format!(
                "已从 Gemini API 拉取 {} 个当前可用多模态模型（已过滤旧版弃用模型）。",
                models.len()
            ));
            if models.is_empty() {
                models = CURATED_GEMINI_MODELS
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                notice = Some("远端未返回当前代际模型条目，已展示推荐的 Gemini 模型列表。".to_string());
            }

            Ok(ProviderModelListResult {
                provider_id: ctx.config.id.clone(),
                models,
                from_remote: true,
                notice,
            })
        })
    }
}
