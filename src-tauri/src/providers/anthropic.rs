//! Anthropic Messages API provider (`/v1/messages` & `/v1/models`).
//! Sends base64 images (or video contact sheet + keyframes routed by orchestrator)
//! with `x-api-key` and `anthropic-version: 2023-06-01` headers.
//! Supports custom `base_url` for local `wiremock` integration tests and proxies.

use std::time::Instant;

use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::models::{ProviderKind, ProviderModelListResult, ProviderTestResult};
use crate::prompts::{
    build_board_map_system_instruction, build_board_map_user_prompt,
    build_board_schema_system_instruction, build_board_schema_user_prompt,
    build_organize_system_instruction, build_organize_user_prompt,
    build_refine_system_instruction, build_refine_user_prompt,
    build_system_instruction_with_schema, build_user_prompt_detailed,
};
use crate::providers::http::{
    build_http_client, map_http_status_error, normalize_base_url, read_file_as_base64,
    send_text_with_retry, DEFAULT_MAX_RETRIES,
};
use crate::providers::parser::{
    parse_board_map_output, parse_board_schema_output, parse_organize_output, parse_reverse_output,
};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};

pub const DEFAULT_ANTHROPIC_BASE_URL: &str = "https://api.anthropic.com";
pub const ANTHROPIC_API_VERSION: &str = "2023-06-01";

pub const CURATED_ANTHROPIC_MODELS: &[&str] = &[
    "claude-sonnet-4-20250514",
    "claude-opus-4-20250514",
    "claude-3-7-sonnet-20250219",
    "claude-3-5-haiku-20241022",
];

#[derive(Debug, Default, Clone)]
pub struct AnthropicProvider;

impl AnthropicProvider {
    pub fn new() -> Self {
        Self
    }
}

fn resolve_base_url(ctx: &ProviderCallContext) -> String {
    normalize_base_url(ctx.config.base_url.as_deref(), DEFAULT_ANTHROPIC_BASE_URL)
}

fn require_api_key(ctx: &ProviderCallContext) -> AppResult<&str> {
    ctx.trimmed_api_key().ok_or_else(|| {
        AppError::provider_not_configured(
            "Anthropic Claude 尚未配置 API Key，请前往「设置」填入 x-api-key 后重试。",
        )
    })
}

fn normalize_anthropic_image_mime(mime: &str) -> &'static str {
    match mime.trim().to_ascii_lowercase().as_str() {
        "image/png" => "image/png",
        "image/webp" => "image/webp",
        "image/gif" => "image/gif",
        _ => "image/jpeg",
    }
}

fn extract_anthropic_text(body: &str, secrets: &[&str]) -> AppResult<String> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("Anthropic Messages API 返回了无法解析的响应体。")
            .with_details(err.to_string())
            .with_raw_output(body)
            .with_redacted_secrets(secrets)
    })?;

    let mut chunks: Vec<&str> = Vec::new();
    if let Some(content) = json.get("content").and_then(|v| v.as_array()) {
        for block in content {
            if block.get("type").and_then(|v| v.as_str()) == Some("text") {
                if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                    chunks.push(t);
                }
            }
        }
    }

    let joined = chunks.join("\n").trim().to_string();
    if joined.is_empty() {
        return Err(
            AppError::provider_response_invalid("Anthropic 未返回有效文本内容，请稍后重试。")
                .with_raw_output(body)
                .with_redacted_secrets(secrets),
        );
    }

    Ok(joined)
}

fn parse_anthropic_models(body: &str, secrets: &[&str]) -> AppResult<Vec<String>> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("拉取 Anthropic 模型列表失败：远端返回非合法 JSON。")
            .with_details(err.to_string())
            .with_redacted_secrets(secrets)
    })?;

    let mut models: Vec<String> = Vec::new();
    if let Some(arr) = json.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item
                .get("id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if !models.iter().any(|m| m == id) {
                    models.push(id.to_string());
                }
            }
        }
    }
    Ok(models)
}

impl ReverseProvider for AnthropicProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Anthropic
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

            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先指定 Anthropic Claude 模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/v1/messages");

            let (system_prompt, user_text) = if let Some(refine) = &input.refine_context {
                (
                    build_refine_system_instruction(input.media_kind, input.style_bias, true),
                    build_refine_user_prompt(&refine.previous, &refine.instruction),
                )
            } else {
                let keyframe_count = if input.contact_sheet_used {
                    input.image_assets.len().saturating_sub(1)
                } else {
                    input.image_assets.len()
                };
                (
                    build_system_instruction_with_schema(input.media_kind, input.style_bias),
                    build_user_prompt_detailed(
                        input.media_kind,
                        input.style_bias,
                        input.notes.as_deref(),
                        input.width,
                        input.height,
                        input.duration_sec,
                        keyframe_count,
                        input.contact_sheet_used,
                    ),
                )
            };

            let mut content_blocks: Vec<Value> = Vec::new();
            for asset in &input.image_assets {
                if ctx.cancel.is_cancelled() {
                    return Err(AppError::cancelled());
                }
                let (b64, _) = read_file_as_base64(&asset.path).await?;
                content_blocks.push(json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": normalize_anthropic_image_mime(&asset.mime_type),
                        "data": b64
                    }
                }));
            }

            content_blocks.push(json!({
                "type": "text",
                "text": user_text
            }));

            let body = json!({
                "model": model,
                "max_tokens": 4096,
                "system": system_prompt,
                "messages": [
                    {
                        "role": "user",
                        "content": content_blocks
                    }
                ]
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                        .header("content-type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let raw_text = extract_anthropic_text(&resp.body, &secrets)?;
            let parsed = parse_reverse_output(&raw_text)
                .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderRawOutput {
                parsed,
                model_used: model,
                notice: None,
            })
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

            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先指定 Anthropic Claude 模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/v1/messages");

            let system_prompt = build_organize_system_instruction(
                &input.existing_categories,
                &input.existing_tags,
                true,
            );
            let user_text = build_organize_user_prompt(
                &input.item,
                &input.existing_categories,
                &input.existing_tags,
                input.instruction.as_deref(),
                input.image_assets.len(),
            );

            let mut content_blocks: Vec<Value> = Vec::new();
            for asset in input.image_assets.iter().take(4) {
                if ctx.cancel.is_cancelled() {
                    return Err(AppError::cancelled());
                }
                let (b64, _) = read_file_as_base64(&asset.path).await?;
                content_blocks.push(json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": normalize_anthropic_image_mime(&asset.mime_type),
                        "data": b64
                    }
                }));
            }
            content_blocks.push(json!({
                "type": "text",
                "text": user_text
            }));

            let body = json!({
                "model": model,
                "max_tokens": 1024,
                "system": system_prompt,
                "messages": [
                    {
                        "role": "user",
                        "content": content_blocks
                    }
                ]
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                        .header("content-type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let raw_text = extract_anthropic_text(&resp.body, &secrets)?;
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
                notice: None,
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

            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先指定 Anthropic Claude 模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/v1/messages");
            let system_prompt = build_board_schema_system_instruction(true);
            let user_text = build_board_schema_user_prompt(&input.prompt);

            let body = json!({
                "model": model,
                "max_tokens": 4096,
                "system": system_prompt,
                "messages": [
                    {
                        "role": "user",
                        "content": [{ "type": "text", "text": user_text }]
                    }
                ]
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                        .header("content-type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let raw_text = extract_anthropic_text(&resp.body, &secrets)?;
            let schema = parse_board_schema_output(&raw_text)
                .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderBoardSchemaOutput {
                schema,
                model_used: model,
                notice: None,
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

            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先指定 Anthropic Claude 模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/v1/messages");
            let system_prompt = build_board_map_system_instruction(true);
            let user_text = build_board_map_user_prompt(
                &input.board,
                &input.existing_items,
                &input.prompt,
            );

            let body = json!({
                "model": model,
                "max_tokens": 4096,
                "system": system_prompt,
                "messages": [
                    {
                        "role": "user",
                        "content": [{ "type": "text", "text": user_text }]
                    }
                ]
            });

            let resp = send_text_with_retry(
                || {
                    client
                        .post(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                        .header("content-type", "application/json")
                        .json(&body)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let raw_text = extract_anthropic_text(&resp.body, &secrets)?;
            let draft = parse_board_map_output(
                &raw_text,
                &input.existing_items,
                &input.board.summary.fields,
            )
            .map_err(|err| err.with_redacted_secrets(&secrets))?;

            Ok(ProviderBoardMapOutput {
                draft,
                model_used: model,
                notice: None,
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
            let model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ctx.config.default_model)
                .to_string();

            let client = build_http_client(ctx.config.timeout_sec.min(30))?;
            let endpoint = format!("{base_url}/v1/models");

            let resp = send_text_with_retry(
                || {
                    client
                        .get(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                },
                &ctx.cancel,
                1,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            let latency_ms = started.elapsed().as_millis() as u64;
            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let models = parse_anthropic_models(&resp.body, &secrets)?;
            let message = if models.is_empty() {
                format!("Anthropic 连接成功，目标模型「{}」已就绪。", model)
            } else {
                format!(
                    "Anthropic 连接成功，已拉取 {} 个可用模型。",
                    models.len()
                )
            };

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::Anthropic,
                model,
                ok: true,
                latency_ms,
                message,
                details: if models.is_empty() {
                    None
                } else {
                    Some(format!(
                        "示例模型：{}",
                        models.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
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
            let endpoint = format!("{base_url}/v1/models");

            let resp = send_text_with_retry(
                || {
                    client
                        .get(&endpoint)
                        .header("x-api-key", api_key)
                        .header("anthropic-version", ANTHROPIC_API_VERSION)
                },
                &ctx.cancel,
                1,
                &secrets,
                "Anthropic Claude",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "Anthropic Claude",
                    &secrets,
                ));
            }

            let mut models = parse_anthropic_models(&resp.body, &secrets)?;
            let mut notice = Some(format!("已从 Anthropic 拉取 {} 个模型。", models.len()));
            if models.is_empty() {
                models = CURATED_ANTHROPIC_MODELS
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                notice = Some("远端未返回模型条目，已展示推荐的 Claude 模型列表。".to_string());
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
