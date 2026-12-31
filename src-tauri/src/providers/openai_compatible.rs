//! OpenAI-Compatible multimodal provider (`/v1/chat/completions` & `/v1/models`).
//! Supports OpenAI, OpenRouter, SiliconFlow, Qwen-VL, DeepSeek, local Ollama (`http://localhost:11434/v1`),
//! LM Studio, and custom local mock servers (`wiremock`) with optional API Key on loopback URLs.

use std::time::Instant;

use serde_json::{json, Value};

use crate::error::{AppError, AppResult};
use crate::models::{
    ProviderKind, ProviderModelListResult, ProviderTestResult,
};
use crate::prompts::{
    build_board_map_system_instruction, build_board_map_user_prompt,
    build_board_schema_system_instruction, build_board_schema_user_prompt,
    build_organize_system_instruction, build_organize_user_prompt,
    build_refine_system_instruction, build_refine_user_prompt,
    build_system_instruction_with_schema, build_user_prompt_detailed,
};
use crate::providers::http::{
    build_http_client, is_local_base_url, map_http_status_error, normalize_base_url,
    read_file_as_base64, send_text_with_retry, DEFAULT_MAX_RETRIES,
};
use crate::providers::parser::{
    parse_board_map_output, parse_board_schema_output, parse_organize_output, parse_reverse_output,
};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";

#[derive(Debug, Default, Clone)]
pub struct OpenAiCompatibleProvider;

impl OpenAiCompatibleProvider {
    pub fn new() -> Self {
        Self
    }
}

fn resolve_base_url(ctx: &ProviderCallContext) -> String {
    normalize_base_url(ctx.config.base_url.as_deref(), DEFAULT_OPENAI_BASE_URL)
}

fn resolve_auth_key<'a>(ctx: &'a ProviderCallContext, base_url: &str) -> AppResult<Option<&'a str>> {
    match ctx.trimmed_api_key() {
        Some(key) => Ok(Some(key)),
        None if is_local_base_url(base_url) => Ok(None),
        None => Err(AppError::provider_not_configured(
            "该 OpenAI 兼容接口尚未配置 API Key，请在「设置」中填写，或切换为本地 Ollama/LM Studio 地址。",
        )),
    }
}

fn apply_headers(
    mut req: reqwest::RequestBuilder,
    api_key: Option<&str>,
    extra_headers: Option<&std::collections::HashMap<String, String>>,
) -> reqwest::RequestBuilder {
    req = req.header("Content-Type", "application/json");
    if let Some(key) = api_key {
        req = req.bearer_auth(key);
    }
    if let Some(map) = extra_headers {
        for (k, v) in map {
            let key_lower = k.trim().to_ascii_lowercase();
            if key_lower.is_empty()
                || key_lower == "authorization"
                || key_lower == "content-type"
                || key_lower == "host"
            {
                continue;
            }
            req = req.header(k.trim(), v.trim());
        }
    }
    req
}

fn extract_chat_completion_text(body: &str, secrets: &[&str]) -> AppResult<String> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("OpenAI 兼容接口返回了无法解析的 HTTP 响应体。")
            .with_details(err.to_string())
            .with_raw_output(body)
            .with_redacted_secrets(secrets)
    })?;

    let content = json
        .pointer("/choices/0/message/content")
        .ok_or_else(|| {
            AppError::provider_response_invalid("OpenAI 兼容接口响应中缺少 choices[0].message.content。")
                .with_raw_output(body)
                .with_redacted_secrets(secrets)
        })?;

    let text = match content {
        Value::String(s) => s.trim().to_string(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| {
                if p.get("type").and_then(|v| v.as_str()) == Some("text") {
                    p.get("text").and_then(|v| v.as_str())
                } else {
                    p.get("text").and_then(|v| v.as_str())
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    };

    if text.is_empty() {
        return Err(
            AppError::provider_response_invalid("模型返回了空文本内容，请检查模型是否支持视觉输入或重试。")
                .with_raw_output(body)
                .with_redacted_secrets(secrets),
        );
    }

    Ok(text)
}

fn parse_models_list_response(body: &str, secrets: &[&str]) -> AppResult<Vec<String>> {
    let json: Value = serde_json::from_str(body).map_err(|err| {
        AppError::provider_response_invalid("拉取模型列表失败：远端返回非合法 JSON。")
            .with_details(err.to_string())
            .with_redacted_secrets(secrets)
    })?;

    let mut models: Vec<String> = Vec::new();
    let entries = json
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| json.get("models").and_then(|v| v.as_array()));

    if let Some(list) = entries {
        for item in list {
            let id = item
                .get("id")
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(model_id) = id {
                if !models.iter().any(|m| m == model_id) {
                    models.push(model_id.to_string());
                }
            }
        }
    }

    models.sort();
    Ok(models)
}

impl ReverseProvider for OpenAiCompatibleProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenaiCompatible
    }

    fn reverse<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>> {
        Box::pin(async move {
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先在设置或工作台指定模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/chat/completions");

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

            let mut user_content: Vec<Value> = vec![json!({
                "type": "text",
                "text": user_text,
            })];

            // Attach image / contact sheet / keyframes as base64 data URLs
            for asset in &input.image_assets {
                if ctx.cancel.is_cancelled() {
                    return Err(AppError::cancelled());
                }
                let (b64, _size) = read_file_as_base64(&asset.path).await?;
                let data_url = format!("data:{};base64,{}", asset.mime_type, b64);
                user_content.push(json!({
                    "type": "image_url",
                    "image_url": {
                        "url": data_url,
                        "detail": "high"
                    }
                }));
            }

            let build_body = |with_response_format: bool| -> Value {
                let mut payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_content }
                    ],
                    "temperature": 0.4,
                    "max_tokens": 4096
                });
                if with_response_format {
                    payload["response_format"] = json!({ "type": "json_object" });
                }
                payload
            };

            let first_payload = build_body(true);
            let mut resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.post(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                    .json(&first_payload)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            // Fallback once without `response_format` if a compatible backend rejects json_object mode
            if resp.status.as_u16() == 400
                && (resp.body.to_ascii_lowercase().contains("response_format")
                    || resp.body.to_ascii_lowercase().contains("json_object"))
            {
                let fallback_payload = build_body(false);
                resp = send_text_with_retry(
                    || {
                        apply_headers(
                            client.post(&endpoint),
                            api_key,
                            ctx.config.extra_headers.as_ref(),
                        )
                        .json(&fallback_payload)
                    },
                    &ctx.cancel,
                    DEFAULT_MAX_RETRIES,
                    &secrets,
                    "OpenAI 兼容接口",
                )
                .await?;
            }

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let raw_text = extract_chat_completion_text(&resp.body, &secrets)?;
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
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先在设置中指定用于整理的模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/chat/completions");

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

            let user_message_content: Value = if input.image_assets.is_empty() {
                json!(user_text)
            } else {
                let mut parts: Vec<Value> = vec![json!({
                    "type": "text",
                    "text": user_text,
                })];
                for asset in &input.image_assets {
                    if ctx.cancel.is_cancelled() {
                        return Err(AppError::cancelled());
                    }
                    let (b64, _) = read_file_as_base64(&asset.path).await?;
                    parts.push(json!({
                        "type": "image_url",
                        "image_url": {
                            "url": format!("data:{};base64,{}", asset.mime_type, b64),
                            "detail": "auto"
                        }
                    }));
                }
                Value::Array(parts)
            };

            let build_body = |with_response_format: bool| -> Value {
                let mut payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_message_content }
                    ],
                    "temperature": 0.3,
                    "max_tokens": 1024
                });
                if with_response_format {
                    payload["response_format"] = json!({ "type": "json_object" });
                }
                payload
            };

            let first_payload = build_body(true);
            let mut resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.post(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                    .json(&first_payload)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            if resp.status.as_u16() == 400
                && (resp.body.to_ascii_lowercase().contains("response_format")
                    || resp.body.to_ascii_lowercase().contains("json_object"))
            {
                let fallback_payload = build_body(false);
                resp = send_text_with_retry(
                    || {
                        apply_headers(
                            client.post(&endpoint),
                            api_key,
                            ctx.config.extra_headers.as_ref(),
                        )
                        .json(&fallback_payload)
                    },
                    &ctx.cancel,
                    DEFAULT_MAX_RETRIES,
                    &secrets,
                    "OpenAI 兼容接口",
                )
                .await?;
            }

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let raw_text = extract_chat_completion_text(&resp.body, &secrets)?;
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
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先在设置中指定模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/chat/completions");
            let system_prompt = build_board_schema_system_instruction(true);
            let user_text = build_board_schema_user_prompt(&input.prompt);

            let build_body = |with_response_format: bool| -> Value {
                let mut payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_text }
                    ],
                    "temperature": 0.3,
                    "max_tokens": 4096
                });
                if with_response_format {
                    payload["response_format"] = json!({ "type": "json_object" });
                }
                payload
            };

            let first_payload = build_body(true);
            let mut resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.post(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                    .json(&first_payload)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            if resp.status.as_u16() == 400
                && (resp.body.to_ascii_lowercase().contains("response_format")
                    || resp.body.to_ascii_lowercase().contains("json_object"))
            {
                let fallback_payload = build_body(false);
                resp = send_text_with_retry(
                    || {
                        apply_headers(
                            client.post(&endpoint),
                            api_key,
                            ctx.config.extra_headers.as_ref(),
                        )
                        .json(&fallback_payload)
                    },
                    &ctx.cancel,
                    DEFAULT_MAX_RETRIES,
                    &secrets,
                    "OpenAI 兼容接口",
                )
                .await?;
            }

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let raw_text = extract_chat_completion_text(&resp.body, &secrets)?;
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
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let model = if input.model.trim().is_empty() {
                ctx.config.default_model.trim().to_string()
            } else {
                input.model.trim().to_string()
            };
            if model.is_empty() {
                return Err(AppError::validation("请先在设置中指定模型名称。"));
            }

            let client = build_http_client(ctx.config.timeout_sec)?;
            let endpoint = format!("{base_url}/chat/completions");
            let system_prompt = build_board_map_system_instruction(true);
            let user_text = build_board_map_user_prompt(
                &input.board,
                &input.existing_items,
                &input.prompt,
            );

            let build_body = |with_response_format: bool| -> Value {
                let mut payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_text }
                    ],
                    "temperature": 0.3,
                    "max_tokens": 4096
                });
                if with_response_format {
                    payload["response_format"] = json!({ "type": "json_object" });
                }
                payload
            };

            let first_payload = build_body(true);
            let mut resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.post(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                    .json(&first_payload)
                },
                &ctx.cancel,
                DEFAULT_MAX_RETRIES,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            if resp.status.as_u16() == 400
                && (resp.body.to_ascii_lowercase().contains("response_format")
                    || resp.body.to_ascii_lowercase().contains("json_object"))
            {
                let fallback_payload = build_body(false);
                resp = send_text_with_retry(
                    || {
                        apply_headers(
                            client.post(&endpoint),
                            api_key,
                            ctx.config.extra_headers.as_ref(),
                        )
                        .json(&fallback_payload)
                    },
                    &ctx.cancel,
                    DEFAULT_MAX_RETRIES,
                    &secrets,
                    "OpenAI 兼容接口",
                )
                .await?;
            }

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let raw_text = extract_chat_completion_text(&resp.body, &secrets)?;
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
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ctx.config.default_model)
                .to_string();

            let client = build_http_client(ctx.config.timeout_sec.min(30))?;
            let endpoint = format!("{base_url}/models");

            let resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.get(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                },
                &ctx.cancel,
                1,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            let latency_ms = started.elapsed().as_millis() as u64;
            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let models = parse_models_list_response(&resp.body, &secrets)?;
            let model_found = models.iter().any(|m| m == &model);
            let message = if models.is_empty() {
                "连接成功（远端未返回模型列表，请确认模型名称拼写正确）。".to_string()
            } else if model_found {
                format!("连接成功，已拉取 {} 个可用模型且目标模型「{}」已就绪。", models.len(), model)
            } else {
                format!(
                    "连接成功，已拉取 {} 个模型，但未在列表中找到「{}」（部分中转站会隐藏部分模型 ID）。",
                    models.len(),
                    model
                )
            };

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::OpenaiCompatible,
                model,
                ok: true,
                latency_ms,
                message,
                details: if models.is_empty() {
                    None
                } else {
                    Some(format!(
                        "示例模型：{}",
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
            let base_url = resolve_base_url(ctx);
            let api_key = resolve_auth_key(ctx, &base_url)?;
            let secrets = ctx.secrets_to_redact();
            let client = build_http_client(ctx.config.timeout_sec.min(30))?;
            let endpoint = format!("{base_url}/models");

            let resp = send_text_with_retry(
                || {
                    apply_headers(
                        client.get(&endpoint),
                        api_key,
                        ctx.config.extra_headers.as_ref(),
                    )
                },
                &ctx.cancel,
                1,
                &secrets,
                "OpenAI 兼容接口",
            )
            .await?;

            if !resp.status.is_success() {
                return Err(map_http_status_error(
                    resp.status,
                    &resp.body,
                    "OpenAI 兼容接口",
                    &secrets,
                ));
            }

            let models = parse_models_list_response(&resp.body, &secrets)?;
            let notice = if models.is_empty() {
                Some("接口响应成功，但未返回任何模型条目。".to_string())
            } else {
                Some(format!("已从远端拉取 {} 个模型。", models.len()))
            };

            Ok(ProviderModelListResult {
                provider_id: ctx.config.id.clone(),
                models,
                from_remote: true,
                notice,
            })
        })
    }
}
