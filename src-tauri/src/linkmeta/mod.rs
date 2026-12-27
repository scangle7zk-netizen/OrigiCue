//! SSRF-safe public HTTP/HTTPS link metadata fetcher (Open Graph / `<title>` / optional preview image).
//! Owned by `rust-providers`.
//!
//! Security guarantees:
//! - Strictly allows `http://` and `https://` only; zero Cookie/Authorization forwarding; no cookie store.
//! - DNS-pinned requests (`resolve_to_addrs`) rejecting all loopback/private/link-local/CGNAT/reserved IPs.
//! - 8-second request timeout, 2MB streaming HTML cap, 5MB streaming cover-image cap, max 3 same-origin redirects
//!   (re-verifying scheme, origin, and DNS IP on every hop).
//! - Graceful degradation on upstream network/HTTP/parse/image errors (never blocks saving the knowledge item).

pub mod html;
pub mod ssrf;

use std::time::Duration;

use chrono::Utc;
use reqwest::header::LOCATION;
use reqwest::{Client, Url};

use crate::error::{sanitize_sensitive_text, AppError, AppResult};
use crate::models::{FetchLinkMetadataPayload, LinkMetadata, LinkMetadataStatus, MediaKind};
use crate::state::AppState;

pub use html::{decode_html_entities, parse_html_metadata, ParsedHtmlMeta};
pub use ssrf::{
    ensure_same_origin_redirect, is_forbidden_ip, resolve_and_verify_host,
    validate_url_with_policy, LinkFetchPolicy,
};

pub const LINK_FETCH_TIMEOUT_SECS: u64 = 8;
pub const MAX_HTML_BYTES: usize = 2 * 1024 * 1024; // 2 MB
pub const MAX_COVER_IMAGE_BYTES: usize = 5 * 1024 * 1024; // 5 MB
pub const MAX_SAME_ORIGIN_REDIRECTS: usize = 3;

/// Validates that a URL uses `http://` or `https://` and does not target private/loopback/link-local hosts.
pub fn validate_public_http_url(raw_url: &str) -> AppResult<String> {
    let parsed = validate_url_with_policy(raw_url, LinkFetchPolicy::production())?;
    Ok(parsed.to_string())
}

/// Fetches Open Graph / HTML title metadata (and optional small cover image into `media/`) safely
/// under the strict production SSRF policy.
pub async fn fetch_link_metadata_internal(
    state: &AppState,
    payload: &FetchLinkMetadataPayload,
) -> AppResult<LinkMetadata> {
    fetch_link_metadata_with_policy(state, payload, LinkFetchPolicy::production()).await
}

/// Fetches link metadata with an explicit `LinkFetchPolicy` (production code MUST use
/// `LinkFetchPolicy::production()`; `LinkFetchPolicy::allow_private_for_test()` is strictly for
/// local `wiremock` integration tests).
pub async fn fetch_link_metadata_with_policy(
    state: &AppState,
    payload: &FetchLinkMetadataPayload,
    policy: LinkFetchPolicy,
) -> AppResult<LinkMetadata> {
    // Step 1: Hard SSRF & scheme validation (always returns Err if blocked by security policy)
    let initial_url = validate_url_with_policy(&payload.url, policy)?;
    let _initial_addrs = resolve_and_verify_host(&initial_url, policy).await?;

    let fallback_domain = initial_url
        .host_str()
        .map(ToString::to_string)
        .filter(|s| !s.is_empty());
    let now = Utc::now().to_rfc3339();

    // Step 2: Fetch HTML body with manual same-origin redirect verification & 2MB streaming cap
    let html_outcome = fetch_url_bytes_safely(
        &initial_url,
        policy,
        MAX_HTML_BYTES,
        true,
        "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5",
    )
    .await;

    let metadata = match html_outcome {
        Ok((final_url, html_bytes)) => {
            let html_text = String::from_utf8_lossy(&html_bytes);
            let parsed = parse_html_metadata(&html_text, Some(&final_url));

            let (image_media_path, image_absolute_path) = if payload.download_image.unwrap_or(true)
            {
                match parsed.image_url.as_deref() {
                    Some(img_url) => download_cover_image_best_effort(state, img_url, policy).await,
                    None => (None, None),
                }
            } else {
                (None, None)
            };

            let canonical = parsed
                .canonical_url
                .unwrap_or_else(|| final_url.to_string());
            let site_name = parsed
                .site_name
                .or_else(|| final_url.host_str().map(ToString::to_string))
                .or(fallback_domain);

            LinkMetadata {
                title: parsed.title,
                description: parsed.description,
                site_name,
                image_media_path,
                image_absolute_path,
                canonical_url: Some(canonical),
                fetched_at: Some(now),
                status: LinkMetadataStatus::Fetched,
            }
        }
        Err(FetchBytesError::PolicyBlocked(err)) => {
            // Security/SSRF rejections (including on redirect hops) MUST fail loudly
            return Err(err);
        }
        Err(FetchBytesError::UpstreamDegradable(err)) => {
            tracing::warn!(
                error = %sanitize_sensitive_text(&err.message),
                "Link metadata fetch degraded gracefully"
            );
            LinkMetadata {
                title: None,
                description: None,
                site_name: fallback_domain,
                image_media_path: None,
                image_absolute_path: None,
                canonical_url: Some(initial_url.to_string()),
                fetched_at: Some(now),
                status: LinkMetadataStatus::Failed,
            }
        }
    };

    // Step 3: Optionally write back to an existing knowledge item
    if let Some(item_id) = payload
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let _ = state.with_db(|conn| {
            crate::db::update_knowledge_link_metadata(conn, state, item_id, &metadata)
        })?;
    }

    Ok(metadata)
}

fn build_pinned_client(host: &str, addrs: &[std::net::SocketAddr]) -> AppResult<Client> {
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    let mut builder = Client::builder()
        .use_rustls_tls()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(LINK_FETCH_TIMEOUT_SECS))
        .timeout(Duration::from_secs(LINK_FETCH_TIMEOUT_SECS))
        .user_agent("OrigiCue-Desktop/0.1.0 (+https://origicue.local)");

    // Only call resolve_to_addrs for domain hostnames (not literal IPs)
    if unbracketed.parse::<std::net::IpAddr>().is_err() && !addrs.is_empty() {
        builder = builder.resolve_to_addrs(unbracketed, addrs);
    }

    builder.build().map_err(|err| {
        AppError::link_fetch_failed("初始化安全链接抓取客户端失败。")
            .with_details(err.to_string())
    })
}

enum FetchBytesError {
    PolicyBlocked(AppError),
    UpstreamDegradable(AppError),
}

async fn fetch_url_bytes_safely(
    initial_url: &Url,
    policy: LinkFetchPolicy,
    max_bytes: usize,
    truncate_on_overflow: bool,
    accept_header: &str,
) -> Result<(Url, Vec<u8>), FetchBytesError> {
    let mut current_url = initial_url.clone();

    for redirect_count in 0..=MAX_SAME_ORIGIN_REDIRECTS {
        let host = current_url
            .host_str()
            .ok_or_else(|| {
                FetchBytesError::PolicyBlocked(AppError::link_fetch_failed("目标链接缺少有效主机名。"))
            })?
            .to_string();
        let verified_addrs = resolve_and_verify_host(&current_url, policy)
            .await
            .map_err(|err| {
                if err.message.contains("安全策略") {
                    FetchBytesError::PolicyBlocked(err)
                } else {
                    FetchBytesError::UpstreamDegradable(err)
                }
            })?;
        let client = build_pinned_client(&host, &verified_addrs)
            .map_err(FetchBytesError::UpstreamDegradable)?;

        let mut resp = client
            .get(current_url.clone())
            .header("Accept", accept_header)
            .send()
            .await
            .map_err(|err| {
                FetchBytesError::UpstreamDegradable(
                    AppError::link_fetch_failed("抓取网页失败，请检查网络连接或链接可访问性。")
                        .with_details(err.to_string()),
                )
            })?;

        let status = resp.status();
        if status.is_redirection() {
            if redirect_count >= MAX_SAME_ORIGIN_REDIRECTS {
                return Err(FetchBytesError::UpstreamDegradable(
                    AppError::link_fetch_failed("目标网页重定向次数超过限制（最多 3 次）。"),
                ));
            }
            let location = resp
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    FetchBytesError::UpstreamDegradable(AppError::link_fetch_failed(
                        "网页返回重定向但缺少 Location 头。",
                    ))
                })?;

            let next_url = current_url.join(location).map_err(|_| {
                FetchBytesError::PolicyBlocked(AppError::link_fetch_failed(
                    "安全策略已拦截：网页返回了非法的重定向目标地址。",
                ))
            })?;
            let validated_next = validate_url_with_policy(next_url.as_str(), policy)
                .map_err(FetchBytesError::PolicyBlocked)?;
            ensure_same_origin_redirect(&current_url, &validated_next)
                .map_err(FetchBytesError::PolicyBlocked)?;
            current_url = validated_next;
            continue;
        }

        if !status.is_success() {
            return Err(FetchBytesError::UpstreamDegradable(
                AppError::link_fetch_failed(format!(
                    "目标网页返回异常状态码（HTTP {}）。",
                    status.as_u16()
                )),
            ));
        }

        if !truncate_on_overflow {
            if let Some(content_len) = resp.content_length() {
                if content_len > max_bytes as u64 {
                    return Err(FetchBytesError::UpstreamDegradable(
                        AppError::link_fetch_failed("远端封面图体积超过 5MB 上限，已跳过。"),
                    ));
                }
            }
        }

        let mut buf: Vec<u8> = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|err| {
            FetchBytesError::UpstreamDegradable(
                AppError::link_fetch_failed("读取网页响应流失败。").with_details(err.to_string()),
            )
        })? {
            let remaining = max_bytes.saturating_sub(buf.len());
            if remaining == 0 {
                if truncate_on_overflow {
                    break;
                }
                return Err(FetchBytesError::UpstreamDegradable(
                    AppError::link_fetch_failed("远端响应体积超过安全上限。"),
                ));
            }
            if chunk.len() <= remaining {
                buf.extend_from_slice(&chunk);
            } else if truncate_on_overflow {
                buf.extend_from_slice(&chunk[..remaining]);
                break;
            } else {
                return Err(FetchBytesError::UpstreamDegradable(
                    AppError::link_fetch_failed("远端响应体积超过安全上限。"),
                ));
            }
        }

        return Ok((current_url, buf));
    }

    Err(FetchBytesError::UpstreamDegradable(
        AppError::link_fetch_failed("目标网页重定向次数超过限制。"),
    ))
}

async fn download_cover_image_best_effort(
    state: &AppState,
    raw_image_url: &str,
    policy: LinkFetchPolicy,
) -> (Option<String>, Option<String>) {
    let Ok(img_url) = validate_url_with_policy(raw_image_url, policy) else {
        return (None, None);
    };

    let Ok((_final_url, bytes)) = fetch_url_bytes_safely(
        &img_url,
        policy,
        MAX_COVER_IMAGE_BYTES,
        false,
        "image/avif,image/webp,image/png,image/jpeg,*/*;q=0.5",
    )
    .await
    else {
        return (None, None);
    };

    if bytes.is_empty() {
        return (None, None);
    }

    // Validate image magic bytes via `media::detect_media_format` (strictly JPG/PNG/WebP)
    let header_len = bytes.len().min(32);
    let Ok(detected) = crate::media::detect_media_format(&bytes[..header_len], None) else {
        return (None, None);
    };
    if detected.kind != MediaKind::Image {
        return (None, None);
    }

    match crate::storage::save_bytes_to_media(state, &bytes, detected.ext) {
        Ok((rel, abs)) => (Some(rel), Some(abs.to_string_lossy().to_string())),
        Err(_) => (None, None),
    }
}
