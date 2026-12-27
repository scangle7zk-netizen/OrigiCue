//! Offline `.zip` update package safe extraction (Zip Slip / Zip Bomb protection, SemVer & Ed25519
//! pre-verification) and read-only one-time-token localhost HTTP/1.1 loopback server for official
//! `tauri-plugin-updater` verification & installation.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use uuid::Uuid;
use zip::ZipArchive;

use crate::error::{AppError, AppResult};
use crate::updater::validation::{
    compare_versions, parse_latest_manifest, verify_minisign_signature, LatestManifest,
    PlatformArtifact, VersionComparison,
};

pub const MAX_OFFLINE_ZIP_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
pub const MAX_ZIP_ENTRIES: usize = 32;
pub const MAX_EXTRACTED_FILE_BYTES: u64 = 300 * 1024 * 1024; // 300 MiB
pub const MAX_EXTRACTED_TOTAL_BYTES: u64 = 300 * 1024 * 1024; // 300 MiB
const URL_SEGMENT_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}');

const MAX_HTTP_REQUEST_HEAD_BYTES: usize = 8 * 1024;
const HTTP_CONN_TIMEOUT_SECS: u64 = 15;

/// Validated offline update package extracted into a private `TempDir`.
pub struct ExtractedOfflinePackage {
    pub temp_dir: TempDir,
    pub manifest: LatestManifest,
    pub artifact_filename: String,
    pub artifact_path: PathBuf,
    pub artifact_size_bytes: u64,
    pub signature_b64: String,
}

/// Validates a user-selected offline `.zip` file path before opening it.
pub fn validate_offline_zip_path(raw: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("请选择本地离线更新包（.zip 文件）。"));
    }
    if trimmed.contains('\0') || trimmed.chars().any(char::is_control) {
        return Err(AppError::validation("更新包路径包含非法控制字符。"));
    }
    if trimmed.starts_with(r"\\.\") || trimmed.starts_with(r"\\?\") {
        return Err(AppError::validation("安全策略拒绝访问 Windows 设备路径。"));
    }

    let path = PathBuf::from(trimmed);
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppError::validation("更新包路径不允许包含 `..` 相对穿越段。"));
        }
    }

    let is_zip = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if !is_zip {
        return Err(AppError::update_package_invalid(
            "离线更新包仅支持 `.zip` 格式文件。",
        ));
    }

    let meta = fs::metadata(&path).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            AppError::not_found("所选离线更新包文件不存在，请重新选择。")
        } else {
            AppError::update_package_invalid("无法读取离线更新包文件信息。")
                .with_details(err.to_string())
        }
    })?;

    if !meta.is_file() {
        return Err(AppError::update_package_invalid("所选路径不是有效的文件。"));
    }
    if meta.len() == 0 {
        return Err(AppError::update_package_invalid("所选离线更新包为空文件。"));
    }
    if meta.len() > MAX_OFFLINE_ZIP_BYTES {
        return Err(AppError::update_package_invalid(
            "离线更新包体积超过 256 MiB 安全上限，已拒绝加载。",
        ));
    }

    Ok(path)
}

/// Safely extracts and validates an offline `.zip` update package into a fresh `TempDir`:
/// - Enforces entry count, per-file size, and total uncompressed size caps (Zip Bomb protection).
/// - Rejects `..`, absolute paths, drive prefixes, NUL bytes, and Unix symlinks (Zip Slip protection).
/// - Parses `latest.json`, verifies candidate version is strictly higher than `current_version`.
/// - Pre-verifies the Windows installer bytes with `verify_minisign_signature` against `pubkey_b64`
///   (and verifies matching `.sig` file if bundled).
pub fn extract_and_validate_offline_zip(
    zip_path: &Path,
    current_version: &str,
    pubkey_b64: &str,
) -> AppResult<ExtractedOfflinePackage> {
    let meta = fs::metadata(zip_path).map_err(|err| {
        AppError::update_package_invalid("无法读取离线更新包文件。")
            .with_details(err.to_string())
    })?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_OFFLINE_ZIP_BYTES {
        return Err(AppError::update_package_invalid(
            "离线更新包无效或超出 256 MiB 体积限制。",
        ));
    }

    let file = File::open(zip_path).map_err(|err| {
        AppError::update_package_invalid("无法打开离线更新包文件。")
            .with_details(err.to_string())
    })?;

    let mut archive = ZipArchive::new(file).map_err(|err| {
        AppError::update_package_invalid("离线更新包不是有效的 ZIP 压缩文件。")
            .with_details(err.to_string())
    })?;

    if archive.is_empty() {
        return Err(AppError::update_package_invalid("离线更新包内没有任何文件。"));
    }
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(AppError::update_package_invalid(format!(
            "离线更新包条目数过多（{} > {}），已出于安全策略拒绝解压。",
            archive.len(),
            MAX_ZIP_ENTRIES
        )));
    }

    let temp_dir = tempfile::Builder::new()
        .prefix("origicue-update-")
        .tempdir()
        .map_err(|err| {
            AppError::storage("无法创建安全的临时解压目录。").with_details(err.to_string())
        })?;
    let canonical_root = fs::canonicalize(temp_dir.path()).map_err(|err| {
        AppError::storage("无法规范化临时解压目录路径。").with_details(err.to_string())
    })?;

    let mut extracted_files: HashMap<String, PathBuf> = HashMap::new();
    let mut total_written: u64 = 0;

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|err| {
            AppError::update_package_invalid("读取 ZIP 条目失败，压缩包可能已损坏。")
                .with_details(err.to_string())
        })?;

        // Reject Unix symlinks explicitly
        let is_unix_symlink = entry
            .unix_mode()
            .is_some_and(|mode| (mode & 0o170000) == 0o120000);
        if entry.is_symlink() || is_unix_symlink {
            return Err(AppError::update_package_invalid(
                "检测到非法符号链接条目，已出于安全策略拒绝解压更新包。",
            ));
        }

        let raw_name = entry.name().to_string();
        let safe_rel = validate_zip_entry_relative_path(&raw_name, entry.enclosed_name())?;

        if entry.is_dir() {
            continue;
        }

        if entry.size() > MAX_EXTRACTED_FILE_BYTES {
            return Err(AppError::update_package_invalid(
                "更新包内单个文件声明体积超出 300 MiB 安全上限，已拒绝解压。",
            ));
        }

        let dest_path = temp_dir.path().join(&safe_rel);
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)?;
            let canonical_parent = fs::canonicalize(parent).map_err(|err| {
                AppError::update_package_invalid("无法校验临时目录路径安全性。")
                    .with_details(err.to_string())
            })?;
            if !canonical_parent.starts_with(&canonical_root) {
                return Err(AppError::update_package_invalid(
                    "检测到 Zip Slip 路径穿越，已拒绝解压更新包。",
                ));
            }
        }

        let remaining_total = MAX_EXTRACTED_TOTAL_BYTES.saturating_sub(total_written);
        let entry_cap = MAX_EXTRACTED_FILE_BYTES.min(remaining_total);

        let mut out_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest_path)
            .map_err(|err| {
                AppError::update_package_invalid("更新包内存在重复文件名或无法写入临时文件。")
                    .with_details(err.to_string())
            })?;

        // Read strictly at most `entry_cap + 1` bytes so a forged ZIP header cannot cause Zip Bomb OOM/disk exhaustion
        let mut limited = (&mut entry).take(entry_cap.saturating_add(1));
        let copied = io::copy(&mut limited, &mut out_file).map_err(|err| {
            AppError::update_package_invalid("解压离线更新包内容失败。")
                .with_details(err.to_string())
        })?;

        if copied > entry_cap {
            return Err(AppError::update_package_invalid(
                "离线更新包实际解压体积超过 300 MiB 安全上限（疑似压缩炸弹），已中止解压。",
            ));
        }
        total_written = total_written.saturating_add(copied);

        let canonical_dest = fs::canonicalize(&dest_path).map_err(|err| {
            AppError::update_package_invalid("无法校验已解压文件路径。")
                .with_details(err.to_string())
        })?;
        if !canonical_dest.starts_with(&canonical_root) {
            return Err(AppError::update_package_invalid(
                "检测到越界解压路径，已拒绝加载更新包。",
            ));
        }

        let normalized_key = safe_rel
            .components()
            .filter_map(|c| match c {
                Component::Normal(os) => os.to_str(),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/");
        extracted_files.insert(normalized_key, dest_path);
    }

    // 1. Locate & parse `latest.json`
    let manifest_path = find_file_by_basename(&extracted_files, "latest.json").ok_or_else(|| {
        AppError::update_package_invalid(
            "离线更新包缺少必需的 `latest.json` 清单文件，请使用 `build:update` 生成标准更新包。",
        )
    })?;
    let manifest_raw = fs::read_to_string(&manifest_path).map_err(|err| {
        AppError::update_package_invalid("读取离线更新包内的 `latest.json` 失败。")
            .with_details(err.to_string())
    })?;
    let manifest = parse_latest_manifest(&manifest_raw)?;

    // 2. Enforce strictly newer SemVer (prevent same-version reinstall / downgrade attacks)
    match compare_versions(current_version, &manifest.version)? {
        VersionComparison::UpgradeAvailable => {}
        VersionComparison::UpToDate => {
            return Err(AppError::update_package_invalid(format!(
                "离线更新包版本（v{}）与当前版本（v{}）相同，无需重复升级。",
                manifest.version, current_version
            )));
        }
        VersionComparison::DowngradeBlocked => {
            return Err(AppError::update_package_invalid(format!(
                "离线更新包版本（v{}）低于当前版本（v{}），安全策略禁止降级安装。",
                manifest.version, current_version
            )));
        }
    }

    // 3. Locate the Windows installer artifact inside the extracted files
    let win_platform = manifest.windows_x86_64().ok_or_else(|| {
        AppError::update_package_invalid("离线更新包清单缺少 Windows x86_64 平台配置。")
    })?;

    let (artifact_filename, artifact_path) =
        locate_windows_artifact(&extracted_files, win_platform)?;

    // 4. If a companion `<artifact>.sig` file exists in the ZIP, ensure it agrees with `latest.json` signature
    let sig_name = format!("{artifact_filename}.sig");
    if let Some(sig_path) = find_file_by_basename(&extracted_files, &sig_name) {
        let sig_file_content = fs::read_to_string(&sig_path).map_err(|err| {
            AppError::update_signature_invalid("读取离线更新包内的 `.sig` 签名文件失败。")
                .with_details(err.to_string())
        })?;
        if sig_file_content.trim() != win_platform.signature.trim() {
            return Err(AppError::update_signature_invalid(
                "离线更新包内 `.sig` 文件与 `latest.json` 中的签名不一致，已拒绝安装。",
            ));
        }
    }

    // 5. Cryptographically pre-verify installer bytes against embedded Ed25519 pubkey
    let artifact_bytes = fs::read(&artifact_path).map_err(|err| {
        AppError::update_package_invalid("读取离线安装包内容失败。")
            .with_details(err.to_string())
    })?;
    let artifact_size_bytes = artifact_bytes.len() as u64;
    if artifact_size_bytes == 0 {
        return Err(AppError::update_package_invalid("离线安装包文件为空。"));
    }

    verify_minisign_signature(pubkey_b64, &artifact_bytes, &win_platform.signature)?;

    Ok(ExtractedOfflinePackage {
        temp_dir,
        signature_b64: win_platform.signature.trim().to_string(),
        manifest,
        artifact_filename,
        artifact_path,
        artifact_size_bytes,
    })
}

fn validate_zip_entry_relative_path(
    raw_name: &str,
    enclosed_name: Option<PathBuf>,
) -> AppResult<PathBuf> {
    if raw_name.is_empty()
        || raw_name.contains('\0')
        || raw_name.starts_with('/')
        || raw_name.starts_with('\\')
        || raw_name.contains(':')
    {
        return Err(AppError::update_package_invalid(
            "更新包包含非法绝对路径或盘符条目，已拒绝解压。",
        ));
    }

    let normalized = raw_name.replace('\\', "/");
    for seg in normalized.split('/') {
        if seg == ".." {
            return Err(AppError::update_package_invalid(
                "更新包包含 `..` 路径穿越条目（Zip Slip），已拒绝解压。",
            ));
        }
    }

    let enclosed = enclosed_name.ok_or_else(|| {
        AppError::update_package_invalid("更新包包含不安全路径条目，已拒绝解压。")
    })?;

    for comp in enclosed.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(AppError::update_package_invalid(
                    "更新包包含非相对路径组件，已拒绝解压。",
                ));
            }
        }
    }

    Ok(enclosed)
}

fn find_file_by_basename(files: &HashMap<String, PathBuf>, target_name: &str) -> Option<PathBuf> {
    // Prefer root-level exact match first, then case-insensitive basename match
    if let Some(p) = files.get(target_name) {
        return Some(p.clone());
    }
    for path in files.values() {
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(target_name))
        {
            return Some(path.clone());
        }
    }
    None
}

fn locate_windows_artifact(
    files: &HashMap<String, PathBuf>,
    platform: &PlatformArtifact,
) -> AppResult<(String, PathBuf)> {
    // Try extracting expected filename from `platform.url`
    let expected_name = platform
        .url
        .split('?')
        .next()
        .unwrap_or(&platform.url)
        .rsplit('/')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(name) = expected_name {
        if let Some(path) = find_file_by_basename(files, name) {
            let actual_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(name)
                .to_string();
            return Ok((actual_name, path));
        }
    }

    // Fallback: unique `*-setup.exe` or `.exe` / `.msi` installer bundled in the ZIP
    let candidates: Vec<(String, PathBuf)> = files
        .values()
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?;
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".exe") || lower.ends_with(".msi") {
                Some((name.to_string(), p.clone()))
            } else {
                None
            }
        })
        .collect();

    if candidates.len() == 1 {
        return Ok(candidates.into_iter().next().expect("single candidate"));
    }

    Err(AppError::update_package_invalid(
        "离线更新包中未找到与 `latest.json` 匹配的 Windows 安装包文件（.exe / .msi）。",
    ))
}

/// RAII guard for the temporary localhost loopback HTTP server serving a validated offline `.zip`.
/// Dropping this guard immediately stops the server and deletes the extracted `TempDir`.
pub struct OfflineUpdateServerGuard {
    pub manifest_url: String,
    pub artifact_url: String,
    pub token: String,
    pub port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
    _temp_dir: TempDir,
}

impl Drop for OfflineUpdateServerGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

struct LoopbackServerState {
    token: String,
    manifest_json_bytes: Vec<u8>,
    artifact_filename: String,
    artifact_path: PathBuf,
}

/// Starts a read-only HTTP/1.1 loopback server bound strictly to `127.0.0.1:0` with a one-time
/// 64-hex random token. Serves ONLY:
/// - `GET /{token}/latest.json` (in-memory manifest rewritten to point to loopback artifact URL)
/// - `GET /{token}/{artifact_filename}` (streamed installer file with `Content-Length`)
///
/// All other methods/tokens/paths return `403` / `404`.
pub async fn start_offline_loopback_server(
    temp_dir: TempDir,
    manifest: &LatestManifest,
    artifact_filename: String,
    artifact_path: PathBuf,
) -> AppResult<OfflineUpdateServerGuard> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|err| {
        AppError::update_error("无法启动本地回环离线更新服务。").with_details(err.to_string())
    })?;
    let port = listener
        .local_addr()
        .map_err(|err| AppError::update_error("无法获取本地更新服务端口。").with_details(err.to_string()))?
        .port();

    // 64 hex chars = 256 bits of random UUIDv4 entropy
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    // Preserve `.exe` / `.msi` extension verbatim so `tauri-plugin-updater` detects installer type
    let encoded_filename =
        utf8_percent_encode(&artifact_filename, URL_SEGMENT_ENCODE_SET).to_string();
    let manifest_url = format!("http://127.0.0.1:{port}/{token}/latest.json");
    let artifact_url = format!("http://127.0.0.1:{port}/{token}/{encoded_filename}");

    let mut rewritten = manifest.clone();
    let win_artifact = rewritten
        .windows_x86_64()
        .cloned()
        .ok_or_else(|| AppError::update_package_invalid("离线清单缺少 Windows x86_64 条目。"))?;
    let mut updated_platforms = HashMap::new();
    updated_platforms.insert(
        "windows-x86_64".to_string(),
        PlatformArtifact {
            signature: win_artifact.signature,
            url: artifact_url.clone(),
        },
    );
    rewritten.platforms = updated_platforms;

    let manifest_json_bytes = serde_json::to_vec(&rewritten)?;
    let shared = Arc::new(LoopbackServerState {
        token: token.clone(),
        manifest_json_bytes,
        artifact_filename,
        artifact_path,
    });

    let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => {
                    break;
                }
                accept_res = listener.accept() => {
                    match accept_res {
                        Ok((socket, _peer)) => {
                            let st = Arc::clone(&shared);
                            tokio::spawn(async move {
                                let _ = handle_loopback_connection(socket, st).await;
                            });
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    });

    Ok(OfflineUpdateServerGuard {
        manifest_url,
        artifact_url,
        token,
        port,
        shutdown_tx: Some(shutdown_tx),
        _temp_dir: temp_dir,
    })
}

async fn handle_loopback_connection(
    mut socket: TcpStream,
    state: Arc<LoopbackServerState>,
) -> io::Result<()> {
    let mut head_buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];

    let read_res = tokio::time::timeout(Duration::from_secs(HTTP_CONN_TIMEOUT_SECS), async {
        loop {
            let n = socket.read(&mut tmp).await?;
            if n == 0 {
                break;
            }
            head_buf.extend_from_slice(&tmp[..n]);
            if head_buf.windows(4).any(|w| w == b"\r\n\r\n")
                || head_buf.len() >= MAX_HTTP_REQUEST_HEAD_BYTES
            {
                break;
            }
        }
        Ok::<(), io::Error>(())
    })
    .await;

    if read_res.is_err() || head_buf.is_empty() {
        return Ok(());
    }

    let head_str = String::from_utf8_lossy(&head_buf);
    let Some(request_line) = head_str.lines().next() else {
        return write_status_empty(&mut socket, "400 Bad Request").await;
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");

    if method != "GET" {
        return write_status_empty(&mut socket, "403 Forbidden").await;
    }

    let path_only = raw_target.split('?').next().unwrap_or("");
    let trimmed = path_only.trim_start_matches('/');
    let Some((req_token, req_file_raw)) = trimmed.split_once('/') else {
        return write_status_empty(&mut socket, "403 Forbidden").await;
    };

    if !constant_time_eq(req_token.as_bytes(), state.token.as_bytes()) {
        return write_status_empty(&mut socket, "403 Forbidden").await;
    }

    let req_file = percent_decode_str(req_file_raw).decode_utf8_lossy();
    if req_file == "latest.json" {
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            state.manifest_json_bytes.len()
        );
        socket.write_all(header.as_bytes()).await?;
        socket.write_all(&state.manifest_json_bytes).await?;
        socket.flush().await?;
        return Ok(());
    }

    if req_file == state.artifact_filename.as_str() {
        let mut file = match tokio::fs::File::open(&state.artifact_path).await {
            Ok(f) => f,
            Err(_) => return write_status_empty(&mut socket, "404 Not Found").await,
        };
        let file_len = file.metadata().await?.len();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            file_len
        );
        socket.write_all(header.as_bytes()).await?;
        tokio::io::copy(&mut file, &mut socket).await?;
        socket.flush().await?;
        return Ok(());
    }

    write_status_empty(&mut socket, "404 Not Found").await
}

async fn write_status_empty(socket: &mut TcpStream, status: &str) -> io::Result<()> {
    let resp = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    socket.write_all(resp.as_bytes()).await?;
    socket.flush().await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
