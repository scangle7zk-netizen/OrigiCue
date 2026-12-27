//! Update endpoint URL validation, `latest.json` manifest parsing, strict SemVer comparison,
//! and Ed25519 / Minisign signature verification (`minisign-verify`).

use std::collections::HashMap;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use reqwest::Url;
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

/// Embedded Minisign/Ed25519 public key (identical to `src-tauri/tauri.conf.json` `plugins.updater.pubkey`).
/// Private key NEVER enters the repository, source code, or logs.
pub const EMBEDDED_UPDATER_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDM1N0RGQkNERDMxNjNBOUEKUldTYU9oYlR6ZnQ5TlUwSm9rTU9rN0xzenhwcnF2TTBCU2pOSUF6R29UbHN2TnJVT2FIVUV4U1gK";

const MAX_ENDPOINT_URL_LEN: usize = 2048;

/// Result of strict SemVer comparison between current version and candidate update version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionComparison {
    UpgradeAvailable,
    UpToDate,
    DowngradeBlocked,
}

/// Platform artifact descriptor inside Tauri v2 `latest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformArtifact {
    pub signature: String,
    pub url: String,
}

/// Tauri v2 static updater manifest (`latest.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    pub platforms: HashMap<String, PlatformArtifact>,
}

impl LatestManifest {
    /// Returns the Windows x86_64 platform artifact entry (`windows-x86_64` or `windows-x86_64-nsis`).
    pub fn windows_x86_64(&self) -> Option<&PlatformArtifact> {
        self.platforms
            .get("windows-x86_64")
            .or_else(|| self.platforms.get("windows-x86_64-nsis"))
    }
}

/// Validates an update endpoint URL:
/// - Allows `https://` for remote endpoints;
/// - Allows `http://` ONLY for local debugging hosts (`127.0.0.1`, `localhost`, `[::1]`);
/// - Rejects public `http://`, `file://`, embedded credentials, control characters, and oversized URLs.
pub fn validate_update_endpoint_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("更新源 URL 不能为空。"));
    }
    if trimmed.len() > MAX_ENDPOINT_URL_LEN || trimmed.chars().any(char::is_control) {
        return Err(AppError::validation("更新源 URL 包含非法字符或长度超出限制。"));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::validation("更新源 URL 格式无效，请输入合法的 https:// 链接。"))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::validation("安全策略禁止更新源 URL 包含内嵌账号密码。"));
    }

    let host = parsed
        .host_str()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AppError::validation("更新源 URL 缺少有效主机名。"))?;

    let unbracketed = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();

    match parsed.scheme() {
        "https" => Ok(parsed.to_string()),
        "http" => {
            if matches!(unbracketed.as_str(), "127.0.0.1" | "localhost" | "::1") {
                Ok(parsed.to_string())
            } else {
                Err(AppError::validation(
                    "安全策略仅允许公网使用 https:// 更新源（本地测试仅放行 http://127.0.0.1、http://localhost 或 http://[::1]）。",
                ))
            }
        }
        _ => Err(AppError::validation(
            "安全策略不支持该协议，更新源仅允许 https://（或本机调试 http://127.0.0.1 / localhost）。",
        )),
    }
}

/// Parses a SemVer string with lenient optional leading `v`/`V`.
pub fn parse_semver_lenient(raw: &str) -> AppResult<Version> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    Version::parse(stripped).map_err(|err| {
        AppError::update_package_invalid(format!("版本号格式不合法（{}），需遵循 SemVer 规范。", trimmed))
            .with_details(err.to_string())
    })
}

/// Compares `candidate` against `current` strictly using SemVer semantics.
pub fn compare_versions(current: &str, candidate: &str) -> AppResult<VersionComparison> {
    let cur = parse_semver_lenient(current)?;
    let cand = parse_semver_lenient(candidate)?;
    if cand > cur {
        Ok(VersionComparison::UpgradeAvailable)
    } else if cand == cur {
        Ok(VersionComparison::UpToDate)
    } else {
        Ok(VersionComparison::DowngradeBlocked)
    }
}

/// Parses and validates a Tauri v2 `latest.json` manifest string.
pub fn parse_latest_manifest(raw: &str) -> AppResult<LatestManifest> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(AppError::update_package_invalid("更新清单 latest.json 内容为空。"));
    }

    let mut manifest: LatestManifest = serde_json::from_str(trimmed).map_err(|err| {
        AppError::update_package_invalid("更新清单 latest.json 不是有效的 JSON 格式。")
            .with_details(err.to_string())
    })?;

    let normalized_ver = parse_semver_lenient(&manifest.version)?;
    manifest.version = normalized_ver.to_string();

    let win = manifest.windows_x86_64().ok_or_else(|| {
        AppError::update_package_invalid("更新清单 latest.json 缺少 Windows x86_64 平台安装包条目。")
    })?;

    if win.signature.trim().is_empty() {
        return Err(AppError::update_signature_invalid(
            "更新清单 latest.json 缺少 Windows 安装包签名字段，已拒绝升级。",
        ));
    }
    if win.url.trim().is_empty() {
        return Err(AppError::update_package_invalid(
            "更新清单 latest.json 缺少 Windows 安装包地址字段。",
        ));
    }

    Ok(manifest)
}

/// Verifies a payload against a Tauri v2 Base64-encoded Minisign/Ed25519 public key and signature.
/// NEVER bypasses signature verification; any mismatch or 1-byte tampering returns `UpdateSignatureInvalid`.
pub fn verify_minisign_signature(
    pubkey_b64: &str,
    payload: &[u8],
    signature_b64: &str,
) -> AppResult<()> {
    let public_key = decode_minisign_public_key(pubkey_b64)?;
    let signature = decode_minisign_signature(signature_b64)?;

    public_key.verify(payload, &signature, false).map_err(|err| {
        AppError::update_signature_invalid(
            "更新包 Ed25519 数字签名校验失败，文件可能已被篡改或签名不匹配，已拒绝安装。",
        )
        .with_details(err.to_string())
    })
}

fn extract_minisign_pubkey_line(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.to_ascii_lowercase().starts_with("untrusted comment:"))
}

fn decode_minisign_public_key(raw: &str) -> AppResult<PublicKey> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::update_signature_invalid(
            "内置更新公钥为空，无法执行签名校验。",
        ));
    }

    // Case 1: Raw multi-line minisign public key text (`untrusted comment: ...\nRW...`)
    if trimmed.contains('\n') {
        let key_line = extract_minisign_pubkey_line(trimmed).ok_or_else(|| {
            AppError::update_signature_invalid("更新公钥内容缺失密钥行，无法解析。")
        })?;
        return PublicKey::from_base64(key_line).map_err(|err| {
            AppError::update_signature_invalid("更新公钥格式无效，无法解析。")
                .with_details(err.to_string())
        });
    }

    // Case 2: Tauri v2 format — Base64(2-line minisign public key text)
    if let Ok(decoded_bytes) = BASE64_STANDARD.decode(trimmed) {
        if let Ok(decoded_str) = String::from_utf8(decoded_bytes) {
            let decoded_trimmed = decoded_str.trim();
            if decoded_trimmed.contains('\n')
                || decoded_trimmed
                    .to_ascii_lowercase()
                    .starts_with("untrusted comment:")
            {
                let key_line = extract_minisign_pubkey_line(decoded_trimmed).ok_or_else(|| {
                    AppError::update_signature_invalid("更新公钥内容损坏，缺少密钥行。")
                })?;
                return PublicKey::from_base64(key_line).map_err(|err| {
                    AppError::update_signature_invalid("更新公钥内容损坏，无法解析。")
                        .with_details(err.to_string())
                });
            }
        }
    }

    // Case 3: Direct single-line Minisign Base64 key (`RW...`)
    PublicKey::from_base64(trimmed).map_err(|err| {
        AppError::update_signature_invalid("更新公钥 Base64 解码失败。")
            .with_details(err.to_string())
    })
}

fn decode_minisign_signature(raw: &str) -> AppResult<Signature> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::update_signature_invalid("更新包签名为空，已拒绝安装。"));
    }

    if trimmed.contains('\n') || trimmed.starts_with("untrusted comment:") {
        return Signature::decode(trimmed).map_err(|err| {
            AppError::update_signature_invalid("更新包签名格式无效，已拒绝安装。")
                .with_details(err.to_string())
        });
    }

    // Tauri v2 `.sig` & `latest.json` encode the 4-line minisign signature as Base64
    let decoded_bytes = BASE64_STANDARD.decode(trimmed).map_err(|err| {
        AppError::update_signature_invalid("更新包签名 Base64 编码无效，已拒绝安装。")
            .with_details(err.to_string())
    })?;
    let decoded_str = String::from_utf8(decoded_bytes).map_err(|err| {
        AppError::update_signature_invalid("更新包签名内容非有效 UTF-8 文本，已拒绝安装。")
            .with_details(err.to_string())
    })?;

    Signature::decode(decoded_str.trim()).map_err(|err| {
        AppError::update_signature_invalid("更新包 Minisign 签名结构无效，已拒绝安装。")
            .with_details(err.to_string())
    })
}
