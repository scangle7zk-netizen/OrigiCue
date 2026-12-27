//! Signed in-app updater Tauri commands (online `latest.json` + offline `.zip`).
//! Owned by `rust-providers`.

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::{AppSettings, UpdateCheckResult, UpdateReadyInfo};
use crate::state::AppState;

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    endpoint_override: Option<String>,
    include_skipped: Option<bool>,
) -> AppResult<UpdateCheckResult> {
    crate::updater::check_for_updates_internal(
        &app,
        &state,
        endpoint_override.as_deref(),
        include_skipped.unwrap_or(false),
    )
    .await
}

#[tauri::command]
pub async fn prepare_offline_update_package(
    app: AppHandle,
    state: State<'_, AppState>,
    zip_path: String,
) -> AppResult<UpdateCheckResult> {
    crate::updater::prepare_offline_update_package_internal(&app, &state, &zip_path).await
}

#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> AppResult<UpdateReadyInfo> {
    crate::updater::download_update_internal(&app, &state, request_id.as_deref()).await
}

#[tauri::command]
pub async fn install_downloaded_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<()> {
    crate::updater::install_downloaded_update_internal(&app, &state).await
}

#[tauri::command]
pub async fn cancel_update_download(
    state: State<'_, AppState>,
    request_id: Option<String>,
) -> AppResult<bool> {
    crate::updater::cancel_update_download_internal(&state, request_id.as_deref()).await
}

#[tauri::command]
pub fn skip_update_version(
    state: State<'_, AppState>,
    version: Option<String>,
) -> AppResult<AppSettings> {
    crate::updater::skip_update_version_internal(&state, version.as_deref())
}
