//! Unified HTTP client wrapper (reqwest + rustls) with configurable timeouts,
//! bounded exponential-backoff retries (429 / 5xx / transient network errors only),
//! cooperative cancellation via `CancelToken` (`tokio::select!`), Chinese error mapping,
//! and strict secret redaction for all logs and error payloads.

use std::path::Path;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use reqwest::header::HeaderMap;
use reqwest::{Client, RequestBuilder, StatusCode};

use crate::error::{sanitize_with_secrets, AppError, AppResult};
use crate::state::CancelToken;

pub const DEFAULT_HTTP_TIMEOUT_SEC: u32 = 90;
pub const MIN_HTTP_TIMEOUT_SEC: u32 = 10;
pub const MAX_HTTP_TIMEOUT_SEC: u32 = 600;
pub const DEFAULT_MAX_RETRIES: u32 = 2;

/// Completed HTTP response payload buffered safely under cancellation.
#[derive(Debug, Clone)]
pub struct HttpTextResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

/// Builds a rustls-backed `reqwest::Client` with bounded connect & request timeouts.
pub fn build_http_client(timeout_sec: u32) -> AppResult<Client> {
    let effective_timeout = if timeout_sec == 0 {
        DEFAULT_HTTP_TIMEOUT_SEC
    } else {
        timeout_sec.clamp(MIN_HTTP_TIMEOUT_SEC, MAX_HTTP_TIMEOUT_SEC)
    };

    let same_origin_redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 3 {
            return attempt.error("上游接口重定向次数过多，已中止请求。");
        }
        if let Some(prev) = attempt.previous().last() {
            let same_origin = prev.scheme() == attempt.url().scheme()
                && prev.host_str().map(str::to_ascii_lowercase)
                    == attempt.url().host_str().map(str::to_ascii_lowercase)
                && prev.port_or_known_default() == attempt.url().port_or_known_default();
            if !same_origin {
                return attempt.error("已拦截跨源重定向请求，防止鉴权头外泄。");
            }
        }
        attempt.follow()
    });

    Client::builder()
        .use_rustls_tls()
        .redirect(same_origin_redirect)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(u64::from(effective_timeout)))
        .user_agent("OrigiCue-Desktop/0.1.0")
        .build()
        .map_err(|err| {
            AppError::provider_network("初始化安全 HTTP 客户端失败，请检查系统网络环境。")
                .with_details(err.to_string())
        })
}

/// Executes an HTTP request with bounded exponential backoff retries (only on 429, 5xx,
/// and transient transport errors) while listening to `CancelToken` via `tokio::select!`.
pub async fn send_text_with_retry<F>(
    mut build_request: F,
    cancel: &CancelToken,
    max_retries: u32,
    secrets: &[&str],
    provider_label: &str,
) -> AppResult<HttpTextResponse>
where
    F: FnMut() -> RequestBuilder,
{
    let mut attempt: u32 = 0;

    loop {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }

        let request = build_request();
        let send_result = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(AppError::cancelled());
            }
            res = request.send() => res,
        };

        match send_result {
            Ok(response) => {
                let status = response.status();
                let headers = response.headers().clone();

                let body_result = tokio::select! {
                    _ = cancel.cancelled() => {
                        return Err(AppError::cancelled());
                    }
                    res = response.text() => res,
                };

                let body = match body_result {
                    Ok(text) => text,
                    Err(err) => {
                        if attempt < max_retries && is_retryable_transport_error(&err) {
                            attempt += 1;
                            sleep_with_cancel(backoff_duration(attempt, None), cancel).await?;
                            continue;
                        }
                        return Err(map_transport_error(&err, provider_label, secrets));
                    }
                };

                if is_retryable_status(status) && attempt < max_retries {
                    let retry_after = parse_retry_after_secs(&headers);
                    attempt += 1;
                    tracing::warn!(
                        provider = provider_label,
                        status = status.as_u16(),
                        attempt = attempt,
                        "Transient upstream HTTP status; retrying after backoff"
                    );
                    sleep_with_cancel(backoff_duration(attempt, retry_after), cancel).await?;
                    continue;
                }

                return Ok(HttpTextResponse {
                    status,
                    headers,
                    body,
                });
            }
            Err(err) => {
                if attempt < max_retries && is_retryable_transport_error(&err) {
                    attempt += 1;
                    tracing::warn!(
                        provider = provider_label,
                        attempt = attempt,
                        error = %sanitize_with_secrets(&err.to_string(), secrets),
                        "Transient upstream network error; retrying after backoff"
                    );
                    sleep_with_cancel(backoff_duration(attempt, None), cancel).await?;
                    continue;
                }
                return Err(map_transport_error(&err, provider_label, secrets));
            }
        }
    }
}

/// Sleeps for `duration` while remaining immediately interruptible by `cancel`.
pub async fn sleep_with_cancel(duration: Duration, cancel: &CancelToken) -> AppResult<()> {
    tokio::select! {
        _ = cancel.cancelled() => Err(AppError::cancelled()),
        _ = tokio::time::sleep(duration) => Ok(()),
    }
}

/// Maps non-2xx HTTP status codes and upstream response bodies into sanitized Chinese `AppError`.
pub fn map_http_status_error(
    status: StatusCode,
    body: &str,
    provider_label: &str,
    secrets: &[&str],
) -> AppError {
    let code_num = status.as_u16();
    let detail_snippet = extract_upstream_error_message(body, secrets);
    let details = if detail_snippet.is_empty() {
        format!("HTTP {code_num}")
    } else {
        format!("HTTP {code_num}: {detail_snippet}")
    };

    let err = match code_num {
        401 | 403 => AppError::provider_auth(format!(
            "{provider_label} 鉴权失败（HTTP {code_num}），请检查设置中的 API Key 与模型访问权限。"
        )),
        408 | 504 => AppError::provider_timeout(format!(
            "{provider_label} 响应超时（HTTP {code_num}），请检查网络连接或适当调大超时时间。"
        )),
        429 => AppError::provider_rate_limited(format!(
            "{provider_label} 请求频率或配额已达上限（HTTP 429），请稍后重试或切换模型/Mock 模式。"
        )),
        404 => AppError::provider_network(format!(
            "{provider_label} 接口地址或所选模型不存在（HTTP 404），请检查 Base URL 与模型名称。"
        )),
        400 | 422 => AppError::validation(format!(
            "{provider_label} 拒绝了当前请求参数（HTTP {code_num}），请检查模型是否支持视觉输入或参数配置。"
        )),
        500..=599 => AppError::provider_network(format!(
            "{provider_label} 远端服务暂时不可用（HTTP {code_num}），请稍后重试。"
        )),
        _ => AppError::provider_network(format!(
            "{provider_label} 返回异常状态（HTTP {code_num}），请检查接口配置后重试。"
        )),
    };

    err.with_details(details).with_redacted_secrets(secrets)
}

/// Maps `reqwest::Error` into sanitized Chinese `AppError`.
pub fn map_transport_error(
    err: &reqwest::Error,
    provider_label: &str,
    secrets: &[&str],
) -> AppError {
    let clean_err = sanitize_with_secrets(&err.to_string(), secrets);
    if err.is_timeout() {
        AppError::provider_timeout(format!(
            "{provider_label} 请求超时，请检查网络连接、代理设置或适当调大超时时间。"
        ))
        .with_details(clean_err)
        .with_redacted_secrets(secrets)
    } else {
        AppError::provider_network(format!(
            "无法连接到 {provider_label}，请检查网络、代理或自定义 Base URL 配置。"
        ))
        .with_details(clean_err)
        .with_redacted_secrets(secrets)
    }
}

/// Checks if a URL targets a loopback/local host (Ollama, LM Studio, local wiremock tests).
pub fn is_local_base_url(base_url: &str) -> bool {
    let lower = base_url.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .unwrap_or(&lower);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0")
}

/// Normalizes a base URL by trimming whitespace and trailing slashes.
pub fn normalize_base_url(base_url: Option<&str>, default_url: &str) -> String {
    let raw = base_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_url);
    raw.trim_end_matches('/').to_string()
}

/// Infers MIME type from local file extension.
pub fn infer_mime_from_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

/// Reads a local media file asynchronously and encodes it to Base64 along with byte length.
pub async fn read_file_as_base64(path: &Path) -> AppResult<(String, u64)> {
    let bytes = tokio::fs::read(path).await.map_err(|err| {
        AppError::storage("读取本地媒体文件失败，请确认文件仍然存在。")
            .with_details(err.to_string())
    })?;
    let size = bytes.len() as u64;
    Ok((BASE64_STANDARD.encode(&bytes), size))
}

fn is_retryable_status(status: StatusCode) -> bool {
    matches!(
        status.as_u16(),
        429 | 500 | 502 | 503 | 504
    )
}

fn is_retryable_transport_error(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect() || err.is_body()
}

fn parse_retry_after_secs(headers: &HeaderMap) -> Option<u64> {
    let raw = headers.get("retry-after")?.to_str().ok()?.trim();
    raw.parse::<u64>().ok().map(|s| s.clamp(1, 10))
}

fn backoff_duration(attempt: u32, retry_after_secs: Option<u64>) -> Duration {
    if let Some(secs) = retry_after_secs {
        return Duration::from_secs(secs);
    }
    let ms = match attempt {
        1 => 600,
        2 => 1_800,
        _ => 3_500,
    };
    Duration::from_millis(ms)
}

fn extract_upstream_error_message(body: &str, secrets: &[&str]) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(msg) = json
            .pointer("/error/message")
            .and_then(|v| v.as_str())
            .or_else(|| json.pointer("/message").and_then(|v| v.as_str()))
            .or_else(|| json.pointer("/error").and_then(|v| v.as_str()))
        {
            return sanitize_with_secrets(msg, secrets);
        }
    }

    sanitize_with_secrets(trimmed, secrets)
}
