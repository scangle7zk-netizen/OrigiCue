//! SSRF protection and DNS-pinning validation for public HTTP/HTTPS link fetching.
//!
//! Security policy (P0):
//! - Allows ONLY `http://` and `https://` URLs with no embedded credentials.
//! - Rejects loopback (`127.0.0.0/8`, `::1`), RFC1918 private (`10/8`, `172.16/12`, `192.168/16`),
//!   IPv6 ULA (`fc00::/7`), link-local (`169.254/16`, `fe80::/10`), CGNAT (`100.64/10`),
//!   multicast, unspecified, broadcast, reserved/benchmark ranges, and IPv4-mapped IPv6 equivalents.
//! - Resolves DNS upfront via `tokio::net::lookup_host` and returns verified `SocketAddr`s for
//!   `reqwest::ClientBuilder::resolve_to_addrs` to defeat DNS rebinding.
//! - Production entrypoints ALWAYS use `LinkFetchPolicy::production()` (`allow_private_ips = false`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::Url;

use crate::error::{AppError, AppResult};

const MAX_URL_LENGTH: usize = 2048;

/// Controls whether loopback/private IPs are permitted (production MUST always be `false`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkFetchPolicy {
    pub allow_private_ips: bool,
}

impl LinkFetchPolicy {
    /// Strict production policy: blocks all loopback, private, link-local, CGNAT, and reserved IPs.
    pub const fn production() -> Self {
        Self {
            allow_private_ips: false,
        }
    }

    /// Explicit test-only policy allowing local loopback mock servers (`wiremock`) during integration tests.
    pub const fn allow_private_for_test() -> Self {
        Self {
            allow_private_ips: true,
        }
    }
}

impl Default for LinkFetchPolicy {
    fn default() -> Self {
        Self::production()
    }
}

/// Returns `true` if `ip` belongs to any loopback, private, link-local, CGNAT, multicast,
/// unspecified, broadcast, documentation, or reserved range that must be blocked for SSRF safety.
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_ipv4(v4),
        IpAddr::V6(v6) => is_forbidden_ipv6(v6),
    }
}

fn is_forbidden_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        // 0.0.0.0/8 ("this network")
        || o[0] == 0
        // 100.64.0.0/10 (Carrier-Grade NAT / shared address space)
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
        // 192.0.0.0/24 (IETF protocol assignments)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)
        // 198.18.0.0/15 (benchmarking)
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        // 240.0.0.0/4 (reserved / future use)
        || o[0] >= 240
}

fn is_forbidden_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_forbidden_ipv4(mapped);
    }
    if let Some(compat) = ip.to_ipv4() {
        return is_forbidden_ipv4(compat);
    }

    let seg = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique Local Addresses fc00::/7
        || (seg[0] & 0xfe00) == 0xfc00
        // Link-Local Unicast fe80::/10
        || (seg[0] & 0xffc0) == 0xfe80
        // Deprecated Site-Local fec0::/10
        || (seg[0] & 0xffc0) == 0xfec0
        // Documentation 2001:db8::/32
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
        // Teredo / 6to4 / discard-only prefixes carrying potential private IPv4 targets
        || (seg[0] == 0x0100 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0)
}

fn is_forbidden_hostname(host: &str) -> bool {
    let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
    lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower.ends_with(".home.arpa")
        || lower.ends_with(".localdomain")
        || lower == "metadata"
        || lower == "metadata.google.internal"
}

/// Validates a URL statically under the given `LinkFetchPolicy`.
/// Production (`allow_private_ips == false`) strictly rejects non-HTTP(S), embedded credentials,
/// localhost/internal hostnames, and literal private/loopback/link-local/CGNAT IPs.
pub fn validate_url_with_policy(raw_url: &str, policy: LinkFetchPolicy) -> AppResult<Url> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("链接地址不能为空。"));
    }
    if trimmed.len() > MAX_URL_LENGTH || trimmed.chars().any(char::is_control) {
        return Err(AppError::validation("链接地址格式非法或长度超出限制。"));
    }

    let parsed = Url::parse(trimmed).map_err(|_| {
        AppError::link_fetch_failed("链接格式无效，请输入以 http:// 或 https:// 开头的完整网址。")
    })?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::link_fetch_failed(
            "安全策略仅支持抓取 http:// 或 https:// 协议的网页链接。",
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::link_fetch_failed(
            "安全策略禁止抓取包含内嵌账号密码的链接。",
        ));
    }

    let host = parsed
        .host_str()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AppError::link_fetch_failed("链接缺少有效的主机域名。"))?;

    if !policy.allow_private_ips {
        if is_forbidden_hostname(host) {
            return Err(AppError::link_fetch_failed(
                "安全策略已拦截本地或内网域名，仅允许抓取公网网页链接。",
            ));
        }

        let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = unbracketed.parse::<IpAddr>() {
            if is_forbidden_ip(ip) {
                return Err(AppError::link_fetch_failed(
                    "安全策略已拦截回环、内网、链路本地或保留 IP 地址。",
                ));
            }
        }
    }

    Ok(parsed)
}

/// Checks whether `target` stays strictly same-origin with `origin` (same scheme, host, port)
/// and does not downgrade HTTPS to HTTP.
pub fn ensure_same_origin_redirect(origin: &Url, target: &Url) -> AppResult<()> {
    if origin.scheme() == "https" && target.scheme() != "https" {
        return Err(AppError::link_fetch_failed(
            "安全策略已拦截从 HTTPS 降级为 HTTP 的重定向。",
        ));
    }

    let same_scheme = origin.scheme() == target.scheme();
    let same_host = origin.host_str().map(str::to_ascii_lowercase)
        == target.host_str().map(str::to_ascii_lowercase);
    let same_port = origin.port_or_known_default() == target.port_or_known_default();

    if !same_scheme || !same_host || !same_port {
        return Err(AppError::link_fetch_failed(
            "安全策略已拦截跨源重定向，防止潜在 SSRF 跳转。",
        ));
    }
    Ok(())
}

/// Resolves DNS for `url` and validates EVERY returned IP address against `policy`.
/// Returns the verified socket addresses suitable for `reqwest::ClientBuilder::resolve_to_addrs`
/// (preventing DNS rebinding attacks).
pub async fn resolve_and_verify_host(
    url: &Url,
    policy: LinkFetchPolicy,
) -> AppResult<Vec<SocketAddr>> {
    let host = url
        .host_str()
        .ok_or_else(|| AppError::link_fetch_failed("链接缺少有效主机名。"))?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| AppError::link_fetch_failed("链接端口无效。"))?;

    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        if !policy.allow_private_ips && is_forbidden_ip(ip) {
            return Err(AppError::link_fetch_failed(
                "安全策略已拦截回环、内网或保留 IP 地址。",
            ));
        }
        return Ok(vec![SocketAddr::new(ip, port)]);
    }

    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((unbracketed, port))
        .await
        .map_err(|err| {
            AppError::link_fetch_failed("无法解析目标网页域名，请检查网络连接或网址拼写。")
                .with_details(err.to_string())
        })?
        .collect();

    if addrs.is_empty() {
        return Err(AppError::link_fetch_failed("目标域名未返回任何可用 IP 地址。"));
    }

    if !policy.allow_private_ips {
        for addr in &addrs {
            if is_forbidden_ip(addr.ip()) {
                return Err(AppError::link_fetch_failed(
                    "安全策略已拦截：目标域名解析到回环、内网、链路本地或保留 IP 地址。",
                ));
            }
        }
    }

    Ok(addrs)
}
