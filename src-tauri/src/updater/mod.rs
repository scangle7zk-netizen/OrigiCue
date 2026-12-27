//! Signed in-app updater engine (online `latest.json` + offline `.zip` package,
//! sharing official `tauri-plugin-updater` Ed25519 signature verification).
//! Owned by `rust-providers`.

pub mod offline;
pub mod validation;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use chrono::Utc;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};
use uuid::Uuid;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{
    AppSettings, UpdateCheckResult, UpdateProgressEvent, UpdateProgressStage, UpdateReadyInfo,
    UpdateSourceKind, DEFAULT_UPDATE_ENDPOINT, EVENT_UPDATE_PROGRESS,
};
use crate::state::AppState;

pub use offline::{
    extract_and_validate_offline_zip, start_offline_loopback_server, validate_offline_zip_path,
    ExtractedOfflinePackage, OfflineUpdateServerGuard, MAX_EXTRACTED_FILE_BYTES,
    MAX_EXTRACTED_TOTAL_BYTES, MAX_OFFLINE_ZIP_BYTES, MAX_ZIP_ENTRIES,
};
pub use validation::{
    compare_versions, parse_latest_manifest, parse_semver_lenient, validate_update_endpoint_url,
    verify_minisign_signature, LatestManifest, PlatformArtifact, VersionComparison,
    EMBEDDED_UPDATER_PUBKEY,
};

/// Holds the pending or verified update state managed inside `AppState::updater_session`.
pub struct ActiveUpdaterSession {
    pub source: UpdateSourceKind,
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub ready_info: Option<UpdateReadyInfo>,
    pub check_result: Option<UpdateCheckResult>,
    pub pending_update: Option<Update>,
    pub verified_bytes: Option<Vec<u8>>,
    pub offline_guard: Option<OfflineUpdateServerGuard>,
    pub active_download_request_id: Option<String>,
}

struct UpdaterCancelGuard<'a> {
    state: &'a AppState,
    request_id: String,
}

impl Drop for UpdaterCancelGuard<'_> {
    fn drop(&mut self) {
        self.state.remove_cancellation(&self.request_id);
    }
}

fn emit_update_progress(
    app: &AppHandle,
    request_id: &str,
    stage: UpdateProgressStage,
    progress: u8,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    message: impl Into<String>,
) {
    let payload = UpdateProgressEvent {
        request_id: request_id.to_string(),
        stage,
        progress: progress.min(100),
        downloaded_bytes,
        total_bytes,
        message: message.into(),
    };
    let _ = app.emit(EVENT_UPDATE_PROGRESS, payload);
}

fn map_updater_plugin_error(err: tauri_plugin_updater::Error, context: &str) -> AppError {
    let raw = err.to_string();
    let lower = raw.to_ascii_lowercase();
    if lower.contains("signature")
        || lower.contains("minisign")
        || lower.contains("public key")
        || lower.contains("pubkey")
    {
        AppError::update_signature_invalid(
            "更新包 Ed25519 数字签名校验失败，文件可能已被篡改或签名不匹配，已拒绝安装。",
        )
        .with_details(raw)
    } else if lower.contains("json")
        || lower.contains("semver")
        || lower.contains("invalid version")
        || lower.contains("platform")
        || lower.contains("manifest")
    {
        AppError::update_package_invalid(format!("{context}：更新清单格式或版本信息不合法。"))
            .with_details(raw)
    } else {
        AppError::update_error(format!("{context}失败，请检查网络连接或更新源配置后重试。"))
            .with_details(raw)
    }
}

/// Validates the `download_url` returned inside a checked `Update` against the manifest endpoint:
/// - Always passes `validate_update_endpoint_url` (rejecting public `http://`, `file://`, credentials).
/// - When the manifest itself was fetched over `https://`, strictly requires `download_url` to also
///   use `https://` (preventing a remote HTTPS manifest from downgrading to `http://` or loopback).
pub fn validate_download_url_for_endpoint(
    manifest_endpoint: &str,
    download_url: &str,
) -> AppResult<()> {
    let validated_dl = validate_update_endpoint_url(download_url)?;
    let endpoint_is_https = manifest_endpoint
        .trim()
        .to_ascii_lowercase()
        .starts_with("https://");
    if endpoint_is_https && !validated_dl.to_ascii_lowercase().starts_with("https://") {
        return Err(AppError::update_package_invalid(
            "安全策略已拦截：HTTPS 更新清单中的安装包下载地址必须同样使用 https:// 协议。",
        ));
    }
    Ok(())
}

/// Checks for online updates via the official `tauri-plugin-updater` against the configured or
/// overridden `latest.json` endpoint, recording `last_update_check_at` and storing any available
/// `Update` in `AppState::updater_session`.
pub async fn check_for_updates_internal(
    app: &AppHandle,
    state: &AppState,
    endpoint_override: Option<&str>,
    include_skipped: bool,
) -> AppResult<UpdateCheckResult> {
    let settings = state.with_db(crate::db::get_app_settings)?;

    let raw_endpoint = endpoint_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            settings
                .update_endpoint_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(DEFAULT_UPDATE_ENDPOINT);

    let validated_endpoint = validate_update_endpoint_url(raw_endpoint)?;
    let endpoint_url = tauri::Url::parse(&validated_endpoint)
        .map_err(|err| AppError::validation("更新源 URL 解析失败。").with_details(err.to_string()))?;

    // Drop any previous session (including any stale offline loopback server)
    {
        let mut session = state.updater_session.lock().await;
        *session = None;
    }

    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint_url])
        .map_err(|err| map_updater_plugin_error(err, "配置更新源"))?
        .build()
        .map_err(|err| map_updater_plugin_error(err, "初始化更新引擎"))?;

    let checked_update = updater
        .check()
        .await
        .map_err(|err| map_updater_plugin_error(err, "检查在线更新"))?;

    let checked_at = Utc::now().to_rfc3339();
    let _ = state.with_db(|conn| crate::db::record_last_update_check_at(conn, &checked_at));

    let current_version = app.package_info().version.to_string();

    let Some(update) = checked_update else {
        return Ok(UpdateCheckResult {
            available: false,
            current_version: current_version.clone(),
            latest_version: None,
            pub_date: None,
            notes: None,
            source: UpdateSourceKind::Online,
            download_size_bytes: None,
            skipped: false,
            checked_at,
            endpoint_used: validated_endpoint,
            message: format!("当前已是最新版本（v{current_version}）。"),
        });
    };

    // Double-check strict SemVer upgrade invariant
    if compare_versions(&current_version, &update.version)? != VersionComparison::UpgradeAvailable {
        return Ok(UpdateCheckResult {
            available: false,
            current_version: current_version.clone(),
            latest_version: Some(update.version.clone()),
            pub_date: update.date.map(|d| d.to_string()),
            notes: update.body.clone(),
            source: UpdateSourceKind::Online,
            download_size_bytes: None,
            skipped: false,
            checked_at,
            endpoint_used: validated_endpoint,
            message: format!("当前已是最新版本（v{current_version}）。"),
        });
    }

    // Security check: prevent any remote HTTPS manifest from redirecting download_url to insecure http:// / file://
    validate_download_url_for_endpoint(&validated_endpoint, update.download_url.as_str())?;

    let normalized_latest = parse_semver_lenient(&update.version)?.to_string();
    let is_skipped = if include_skipped {
        false
    } else {
        settings
            .skipped_update_version
            .as_deref()
            .and_then(|s| parse_semver_lenient(s).ok())
            .is_some_and(|skipped_ver| skipped_ver.to_string() == normalized_latest)
    };

    let pub_date = update.date.map(|d| d.to_string());
    let notes = update.body.clone();
    let message = if is_skipped {
        format!("发现新版本 v{normalized_latest}（您已选择跳过此版本）。")
    } else {
        format!("发现可用新版本 v{normalized_latest}（当前 v{current_version}）。")
    };

    let result = UpdateCheckResult {
        available: true,
        current_version,
        latest_version: Some(normalized_latest.clone()),
        pub_date: pub_date.clone(),
        notes: notes.clone(),
        source: UpdateSourceKind::Online,
        download_size_bytes: None,
        skipped: is_skipped,
        checked_at,
        endpoint_used: validated_endpoint,
        message,
    };

    let mut session = state.updater_session.lock().await;
    *session = Some(ActiveUpdaterSession {
        source: UpdateSourceKind::Online,
        version: normalized_latest,
        notes,
        pub_date,
        ready_info: None,
        check_result: Some(result.clone()),
        pending_update: Some(update),
        verified_bytes: None,
        offline_guard: None,
        active_download_request_id: None,
    });

    Ok(result)
}

/// Validates and stages a local offline `.zip` update package:
/// 1. Safely extracts to `TempDir` with Zip Slip / Zip Bomb protection.
/// 2. Enforces SemVer strictly greater than current app version and Ed25519 signature pre-check.
/// 3. Starts a read-only one-time-token localhost loopback server and checks via official `tauri-plugin-updater`.
pub async fn prepare_offline_update_package_internal(
    app: &AppHandle,
    state: &AppState,
    zip_path: &str,
) -> AppResult<UpdateCheckResult> {
    // Clear any existing session first
    {
        let mut session = state.updater_session.lock().await;
        *session = None;
    }

    let validated_path = validate_offline_zip_path(zip_path)?;
    let current_version = app.package_info().version.to_string();
    let current_ver_clone = current_version.clone();

    let extracted = tokio::task::spawn_blocking(move || {
        extract_and_validate_offline_zip(
            &validated_path,
            &current_ver_clone,
            EMBEDDED_UPDATER_PUBKEY,
        )
    })
    .await
    .map_err(|err| {
        AppError::update_error("解析离线更新包后台任务异常终止。").with_details(err.to_string())
    })??;

    let artifact_size = extracted.artifact_size_bytes;
    let offline_guard = start_offline_loopback_server(
        extracted.temp_dir,
        &extracted.manifest,
        extracted.artifact_filename,
        extracted.artifact_path,
    )
    .await?;

    let manifest_url = tauri::Url::parse(&offline_guard.manifest_url).map_err(|err| {
        AppError::update_error("构造本地离线更新地址失败。").with_details(err.to_string())
    })?;

    let updater = app
        .updater_builder()
        .endpoints(vec![manifest_url])
        .map_err(|err| map_updater_plugin_error(err, "配置离线更新源"))?
        .build()
        .map_err(|err| map_updater_plugin_error(err, "初始化离线更新引擎"))?;

    // If `check()` fails or returns `None`, `offline_guard` drops automatically (stopping server & deleting TempDir)
    let update = updater
        .check()
        .await
        .map_err(|err| map_updater_plugin_error(err, "校验离线更新包"))?
        .ok_or_else(|| {
            AppError::update_package_invalid(format!(
                "离线更新包版本（v{}）不高于当前版本（v{}），无法升级。",
                extracted.manifest.version, current_version
            ))
        })?;

    // Verify the plugin resolved our exact one-time-token loopback artifact URL
    if update.download_url.as_str() != offline_guard.artifact_url {
        return Err(AppError::update_package_invalid(
            "离线更新包下载地址与本地回环校验地址不一致，已拒绝加载。",
        ));
    }

    let normalized_latest = parse_semver_lenient(&update.version)?.to_string();
    let pub_date = update
        .date
        .map(|d| d.to_string())
        .or_else(|| extracted.manifest.pub_date.clone());
    let notes = update
        .body
        .clone()
        .or_else(|| extracted.manifest.notes.clone());
    let checked_at = Utc::now().to_rfc3339();

    let result = UpdateCheckResult {
        available: true,
        current_version: current_version.clone(),
        latest_version: Some(normalized_latest.clone()),
        pub_date: pub_date.clone(),
        notes: notes.clone(),
        source: UpdateSourceKind::OfflineZip,
        download_size_bytes: Some(artifact_size),
        skipped: false,
        checked_at,
        endpoint_used: "offline-zip".to_string(),
        message: format!(
            "离线更新包 v{normalized_latest} 已通过格式与 Ed25519 预检，可立即验证并升级。"
        ),
    };

    let mut session = state.updater_session.lock().await;
    *session = Some(ActiveUpdaterSession {
        source: UpdateSourceKind::OfflineZip,
        version: normalized_latest,
        notes,
        pub_date,
        ready_info: None,
        check_result: Some(result.clone()),
        pending_update: Some(update),
        verified_bytes: None,
        offline_guard: Some(offline_guard),
        active_download_request_id: None,
    });

    Ok(result)
}

/// Downloads and Ed25519-verifies the pending update using official `tauri_plugin_updater::Update::download`,
/// emitting real-time `origicue://update-progress` events and supporting cooperative cancellation.
pub async fn download_update_internal(
    app: &AppHandle,
    state: &AppState,
    request_id: Option<&str>,
) -> AppResult<UpdateReadyInfo> {
    let req_id = request_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("upd-{}", Uuid::new_v4().simple()));

    let (update, source, version, notes, pub_date) = {
        let mut session_guard = state.updater_session.lock().await;
        let session = session_guard.as_mut().ok_or_else(|| {
            AppError::update_error("当前没有待下载的更新任务，请先检查更新或导入离线更新包。")
        })?;
        let update = session.pending_update.clone().ok_or_else(|| {
            AppError::update_error("待下载的更新会话已失效，请重新检查更新。")
        })?;
        session.active_download_request_id = Some(req_id.clone());
        (
            update,
            session.source,
            session.version.clone(),
            session.notes.clone(),
            session.pub_date.clone(),
        )
    };

    let cancel = state.register_cancellation(&req_id);
    let _cancel_guard = UpdaterCancelGuard {
        state,
        request_id: req_id.clone(),
    };

    emit_update_progress(
        app,
        &req_id,
        UpdateProgressStage::Downloading,
        0,
        0,
        None,
        format!("正在获取并验证 v{version} 更新包..."),
    );

    let downloaded_counter = Arc::new(AtomicU64::new(0));
    let last_reported_pct = Arc::new(AtomicU64::new(u64::MAX));

    let app_for_chunk = app.clone();
    let req_id_for_chunk = req_id.clone();
    let counter_for_chunk = Arc::clone(&downloaded_counter);
    let last_pct_for_chunk = Arc::clone(&last_reported_pct);

    let app_for_finish = app.clone();
    let req_id_for_finish = req_id.clone();
    let counter_for_finish = Arc::clone(&downloaded_counter);

    let download_fut = update.download(
        move |chunk_len, content_len| {
            let total_downloaded =
                counter_for_chunk.fetch_add(chunk_len as u64, Ordering::SeqCst) + chunk_len as u64;
            let pct = match content_len {
                Some(total) if total > 0 => {
                    ((total_downloaded as f64 / total as f64) * 95.0).round() as u8
                }
                _ => 50,
            }
            .min(95);

            let prev = last_pct_for_chunk.swap(u64::from(pct), Ordering::SeqCst);
            if prev != u64::from(pct) {
                emit_update_progress(
                    &app_for_chunk,
                    &req_id_for_chunk,
                    UpdateProgressStage::Downloading,
                    pct,
                    total_downloaded,
                    content_len,
                    format!("正在下载更新包（{pct}%）..."),
                );
            }
        },
        move || {
            let total_downloaded = counter_for_finish.load(Ordering::SeqCst);
            emit_update_progress(
                &app_for_finish,
                &req_id_for_finish,
                UpdateProgressStage::Verifying,
                96,
                total_downloaded,
                Some(total_downloaded),
                "下载完成，正在执行 Ed25519 数字签名校验...",
            );
        },
    );

    let download_outcome = tokio::select! {
        _ = cancel.cancelled() => Err(AppError::cancelled()),
        res = download_fut => res.map_err(|err| map_updater_plugin_error(err, "下载或验签更新包")),
    };

    let verified_bytes = match download_outcome {
        Ok(bytes) => bytes,
        Err(err) => {
            {
                let mut guard = state.updater_session.lock().await;
                if let Some(session) = guard.as_mut() {
                    session.active_download_request_id = None;
                }
            }

            let stage = if err.code == ErrorCode::Cancelled {
                UpdateProgressStage::Cancelled
            } else {
                UpdateProgressStage::Failed
            };
            emit_update_progress(
                app,
                &req_id,
                stage,
                0,
                downloaded_counter.load(Ordering::SeqCst),
                None,
                &err.message,
            );
            return Err(err);
        }
    };

    let downloaded_bytes = verified_bytes.len() as u64;
    let ready_info = UpdateReadyInfo {
        version: version.clone(),
        notes,
        pub_date,
        source,
        downloaded_bytes,
    };

    {
        let mut session_guard = state.updater_session.lock().await;
        if let Some(session) = session_guard.as_mut() {
            session.verified_bytes = Some(verified_bytes);
            session.ready_info = Some(ready_info.clone());
            session.active_download_request_id = None;
            // Immediately stop temporary loopback server & clean up TempDir once bytes are verified in memory
            session.offline_guard = None;
        }
    }

    emit_update_progress(
        app,
        &req_id,
        UpdateProgressStage::Ready,
        100,
        downloaded_bytes,
        Some(downloaded_bytes),
        format!("v{version} 已通过 Ed25519 签名校验，可立即重启安装。"),
    );

    Ok(ready_info)
}

/// Installs the previously downloaded and Ed25519-verified update bytes via official
/// `tauri_plugin_updater::Update::install`, then restarts the app into the new version.
pub async fn install_downloaded_update_internal(
    app: &AppHandle,
    state: &AppState,
) -> AppResult<()> {
    let (update, verified_bytes, version) = {
        let mut session_guard = state.updater_session.lock().await;
        let session = session_guard.as_mut().ok_or_else(|| {
            AppError::update_error("尚未准备已验签的更新包，请先检查并下载更新。")
        })?;
        // Ensure any offline server guard is released before launching the installer
        session.offline_guard = None;

        let update = session.pending_update.clone().ok_or_else(|| {
            AppError::update_error("更新会话缺少待安装信息，请重新检查更新。")
        })?;
        let bytes = session.verified_bytes.take().ok_or_else(|| {
            AppError::update_error("更新包尚未完成下载与验签，请先点击下载更新。")
        })?;
        (update, bytes, session.version.clone())
    };

    let req_id = format!("install-{}", Uuid::new_v4().simple());
    let total_len = verified_bytes.len() as u64;
    emit_update_progress(
        app,
        &req_id,
        UpdateProgressStage::Installing,
        100,
        total_len,
        Some(total_len),
        format!("正在安装 v{version}，完成后将自动重启（本地数据与密钥 100% 保留）..."),
    );

    // Prevent the main-window minimize-to-tray handler from blocking installer exit
    state.mark_quitting();

    let install_res = update.install(&verified_bytes);
    if let Err(err) = install_res {
        state.reset_quitting();
        // Restore verified bytes so the user can retry installation without re-downloading
        {
            let mut session_guard = state.updater_session.lock().await;
            if let Some(session) = session_guard.as_mut() {
                session.verified_bytes = Some(verified_bytes);
            }
        }
        let mapped = map_updater_plugin_error(err, "安装更新包");
        emit_update_progress(
            app,
            &req_id,
            UpdateProgressStage::Failed,
            0,
            total_len,
            Some(total_len),
            &mapped.message,
        );
        return Err(mapped);
    }

    // Restart into the newly installed application binary (diverges: `-> !`)
    app.restart();
}

/// Cancels an in-flight update download by explicit `request_id` or the currently active download.
pub async fn cancel_update_download_internal(
    state: &AppState,
    request_id: Option<&str>,
) -> AppResult<bool> {
    if let Some(id) = request_id.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(state.cancel_request(id));
    }

    let active_id = {
        let guard = state.updater_session.lock().await;
        guard
            .as_ref()
            .and_then(|s| s.active_download_request_id.clone())
    };

    Ok(active_id
        .as_deref()
        .is_some_and(|id| state.cancel_request(id)))
}

/// Persists (or clears) the skipped update version in SQLite `app_settings`.
pub fn skip_update_version_internal(
    state: &AppState,
    version: Option<&str>,
) -> AppResult<AppSettings> {
    state.with_db(|conn| crate::db::set_skipped_update_version(conn, version))
}
