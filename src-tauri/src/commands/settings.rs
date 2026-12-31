//! Application settings and Provider configuration Tauri commands.
//! Owned by `rust-core`.

use tauri::{AppHandle, Emitter, State};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::db;
use crate::error::{sanitize_sensitive_text, AppError, AppResult};
use crate::media;
use crate::models::{
    AppSettings, ProviderConfig, ProviderSecretStatus, SettingsChangedEvent,
    UpdateSettingsPayload, UpsertProviderPayload, EVENT_SETTINGS_CHANGED,
    MAX_VIDEO_DURATION_SEC, MAX_VIDEO_SIZE_MB,
};
use crate::secrets;
use crate::state::AppState;

const MIN_VIDEO_SIZE_MB: u32 = 1;
const MIN_VIDEO_DURATION_SEC: u32 = 5;
const MIN_VIDEO_KEYFRAME_COUNT: u32 = 1;
const MAX_VIDEO_KEYFRAME_COUNT: u32 = 12;

fn update_global_shortcut(
    app: &AppHandle,
    state: &AppState,
    previous_persisted: &str,
    next_shortcut: &str,
) -> AppResult<()> {
    let trimmed = next_shortcut.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || trimmed.chars().any(char::is_control)
    {
        return Err(AppError::validation(
            "全局快捷键格式无效，例如请输入 Ctrl+Shift+O。",
        ));
    }

    let previous_active = state
        .active_shortcut()
        .unwrap_or_else(|| previous_persisted.trim().to_string());

    if previous_active == trimmed {
        return Ok(());
    }

    if !previous_active.is_empty() {
        let _ = app.global_shortcut().unregister(previous_active.as_str());
    }

    match app.global_shortcut().register(trimmed) {
        Ok(()) => {
            state.set_active_shortcut(Some(trimmed.to_string()));
            state.update_tray_shortcut_label(trimmed);
            tracing::info!("Updated global shortcut to: {trimmed}");
            Ok(())
        }
        Err(err) => {
            // Roll back to previous shortcut on conflict/parse error
            if !previous_active.is_empty()
                && app
                    .global_shortcut()
                    .register(previous_active.as_str())
                    .is_ok()
            {
                state.set_active_shortcut(Some(previous_active));
            }
            Err(AppError::validation(format!(
                "全局快捷键「{trimmed}」注册失败，可能格式无效或已被其他应用占用，请更换组合键。"
            ))
            .with_details(sanitize_sensitive_text(&err.to_string())))
        }
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    state.with_db(db::get_app_settings)
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: UpdateSettingsPayload,
) -> AppResult<AppSettings> {
    let current = state.with_db(db::get_app_settings)?;
    let mut next = current.clone();

    if let Some(ref provider_id) = payload.image_provider_id {
        let trimmed = provider_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("图片默认 Provider 不能为空。"));
        }
        let exists = state.with_db(|conn| db::provider_exists(conn, trimmed))?;
        if !exists {
            return Err(AppError::not_found("所选图片默认 Provider 不存在。"));
        }
        next.image_provider_id = trimmed.to_string();
    }

    if let Some(ref model) = payload.image_model {
        let trimmed = model.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 128 {
            return Err(AppError::validation("图片默认模型名称无效。"));
        }
        next.image_model = trimmed.to_string();
    }

    if let Some(ref provider_id) = payload.video_provider_id {
        let trimmed = provider_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("视频默认 Provider 不能为空。"));
        }
        let exists = state.with_db(|conn| db::provider_exists(conn, trimmed))?;
        if !exists {
            return Err(AppError::not_found("所选视频默认 Provider 不存在。"));
        }
        next.video_provider_id = trimmed.to_string();
    }

    if let Some(ref model) = payload.video_model {
        let trimmed = model.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 128 {
            return Err(AppError::validation("视频默认模型名称无效。"));
        }
        next.video_model = trimmed.to_string();
    }

    if let Some(ref provider_id) = payload.default_organize_provider_id {
        let trimmed = provider_id.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("知识整理默认 Provider 不能为空。"));
        }
        let exists = state.with_db(|conn| db::provider_exists(conn, trimmed))?;
        if !exists {
            return Err(AppError::not_found("所选知识整理默认 Provider 不存在。"));
        }
        next.default_organize_provider_id = trimmed.to_string();
    }

    if let Some(ref model) = payload.default_organize_model {
        let trimmed = model.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 128 {
            return Err(AppError::validation("知识整理默认模型名称无效。"));
        }
        next.default_organize_model = trimmed.to_string();
    }

    if let Some(style_bias) = payload.default_style_bias {
        next.default_style_bias = style_bias;
    }

    if let Some(size_mb) = payload.max_video_size_mb {
        if !(MIN_VIDEO_SIZE_MB..=MAX_VIDEO_SIZE_MB).contains(&size_mb) {
            return Err(AppError::validation(format!(
                "视频大小上限需在 {MIN_VIDEO_SIZE_MB}MB 至 {MAX_VIDEO_SIZE_MB}MB 之间。"
            )));
        }
        next.max_video_size_mb = size_mb;
    }

    if let Some(duration_sec) = payload.max_video_duration_sec {
        if !(MIN_VIDEO_DURATION_SEC..=MAX_VIDEO_DURATION_SEC).contains(&duration_sec) {
            return Err(AppError::validation(format!(
                "视频时长上限需在 {MIN_VIDEO_DURATION_SEC} 秒至 {MAX_VIDEO_DURATION_SEC} 秒之间。"
            )));
        }
        next.max_video_duration_sec = duration_sec;
    }

    if let Some(kf_count) = payload.video_keyframe_count {
        if !(MIN_VIDEO_KEYFRAME_COUNT..=MAX_VIDEO_KEYFRAME_COUNT).contains(&kf_count) {
            return Err(AppError::validation(format!(
                "视频关键帧抽取数量需在 {MIN_VIDEO_KEYFRAME_COUNT} 至 {MAX_VIDEO_KEYFRAME_COUNT} 之间。"
            )));
        }
        next.video_keyframe_count = kf_count;
    }

    let mut ffmpeg_path_changed = false;
    if let Some(ref custom_path_opt) = payload.ffmpeg_custom_path {
        let normalized = custom_path_opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.chars().any(|c| c == '\r' || c == '\n' || c == '\0') {
                    Err(AppError::validation("FFmpeg 自定义路径包含非法字符。"))
                } else {
                    Ok(s.to_string())
                }
            })
            .transpose()?;
        if normalized != current.ffmpeg_custom_path {
            ffmpeg_path_changed = true;
            next.ffmpeg_custom_path = normalized;
        }
    }

    if let Some(minimize) = payload.minimize_to_tray_on_close {
        next.minimize_to_tray_on_close = minimize;
    }

    if let Some(ref shortcut) = payload.global_shortcut {
        let trimmed = shortcut.trim().to_string();
        update_global_shortcut(&app, &state, &current.global_shortcut, &trimmed)?;
        next.global_shortcut = trimmed;
    }

    if let Some(theme) = payload.theme {
        next.theme = theme;
    }

    if let Some(ref default_proj_opt) = payload.default_project_id {
        let normalized = default_proj_opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        if let Some(ref pid) = normalized {
            let exists = state.with_db(|conn| db::project_exists(conn, pid))?;
            if !exists {
                return Err(AppError::not_found("指定的默认归档项目不存在。"));
            }
        }
        next.default_project_id = normalized;
    }

    if let Some(enable_cli) = payload.enable_experimental_cli_bridge {
        next.enable_experimental_cli_bridge = enable_cli;
    }

    let mut dropzone_changed = false;
    if let Some(enable_dropzone) = payload.dropzone_enabled {
        if enable_dropzone != current.dropzone_enabled {
            dropzone_changed = true;
        }
        next.dropzone_enabled = enable_dropzone;
    }

    if let Some(ui_mode) = payload.ui_mode {
        next.ui_mode = ui_mode;
    }

    if let Some(auto_check) = payload.auto_check_updates {
        next.auto_check_updates = auto_check;
    }

    if let Some(ref endpoint_opt) = payload.update_endpoint_url {
        next.update_endpoint_url = match endpoint_opt.as_deref().map(str::trim) {
            Some(raw) if !raw.is_empty() => {
                Some(db::validate_settings_update_endpoint_url(raw)?)
            }
            _ => None,
        };
    }

    if let Some(ref skipped_opt) = payload.skipped_update_version {
        next.skipped_update_version = db::normalize_optional_semver(skipped_opt.as_deref())?;
    }

    if let Some(ctrl_drag) = payload.knowledge_ctrl_drag_select {
        next.knowledge_ctrl_drag_select = ctrl_drag;
    }

    if let Some(shift_range) = payload.knowledge_shift_range_select {
        next.knowledge_shift_range_select = shift_range;
    }

    if let Some(quick_trash) = payload.knowledge_quick_trash_visible {
        next.knowledge_quick_trash_visible = quick_trash;
    }

    let saved = state.with_db(|conn| db::save_app_settings(conn, &next))?;
    state.set_minimize_to_tray(saved.minimize_to_tray_on_close);

    if dropzone_changed {
        let _ = crate::set_dropzone_window_visible(&app, saved.dropzone_enabled);
    }

    if ffmpeg_path_changed {
        let probed = media::probe_ffmpeg_status(saved.ffmpeg_custom_path.as_deref(), true);
        state.set_cached_ffmpeg_status(probed);
    }

    let event_payload = SettingsChangedEvent {
        theme: saved.theme,
        global_shortcut: saved.global_shortcut.clone(),
        minimize_to_tray_on_close: saved.minimize_to_tray_on_close,
        dropzone_enabled: saved.dropzone_enabled,
        ui_mode: saved.ui_mode,
    };
    let _ = app.emit(EVENT_SETTINGS_CHANGED, event_payload);

    Ok(saved)
}

#[tauri::command]
pub fn list_providers(state: State<'_, AppState>) -> AppResult<Vec<ProviderConfig>> {
    state.with_db(db::list_provider_records)
}

#[tauri::command]
pub fn upsert_provider(
    state: State<'_, AppState>,
    payload: UpsertProviderPayload,
) -> AppResult<ProviderConfig> {
    state.with_db(|conn| db::upsert_provider_record(conn, &payload))
}

#[tauri::command]
pub fn delete_provider(state: State<'_, AppState>, provider_id: String) -> AppResult<()> {
    state.with_db(|conn| db::delete_provider_record(conn, &provider_id))
}

#[tauri::command]
pub fn set_provider_api_key(
    state: State<'_, AppState>,
    provider_id: String,
    api_key: String,
) -> AppResult<ProviderSecretStatus> {
    let trimmed_id = provider_id.trim();
    if trimmed_id.is_empty() {
        return Err(AppError::validation("Provider 标识不能为空。"));
    }

    let exists = state.with_db(|conn| db::provider_exists(conn, trimmed_id))?;
    if !exists {
        return Err(AppError::not_found("未找到指定的 Provider 配置。"));
    }

    let status = secrets::set_provider_api_key(trimmed_id, &api_key)?;
    let _ = state.with_db(|conn| db::touch_provider_updated_at(conn, trimmed_id));
    Ok(status)
}

#[tauri::command]
pub fn clear_provider_api_key(
    state: State<'_, AppState>,
    provider_id: String,
) -> AppResult<ProviderSecretStatus> {
    let trimmed_id = provider_id.trim();
    if trimmed_id.is_empty() {
        return Err(AppError::validation("Provider 标识不能为空。"));
    }

    let exists = state.with_db(|conn| db::provider_exists(conn, trimmed_id))?;
    if !exists {
        return Err(AppError::not_found("未找到指定的 Provider 配置。"));
    }

    let status = secrets::clear_provider_api_key(trimmed_id)?;
    let _ = state.with_db(|conn| db::touch_provider_updated_at(conn, trimmed_id));
    Ok(status)
}
