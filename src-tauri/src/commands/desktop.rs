//! Desktop & system Tauri commands (app info, 3-window control, Explorer reveal,
//! safe external HTTP/HTTPS URL opening, dropzone visibility, clipboard inspection,
//! and sanitized desktop notification helper).
//! Owned by `rust-core`.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use reqwest::Url;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_notification::NotificationExt;

use crate::db;
use crate::error::{sanitize_sensitive_text, AppError, AppResult};
use crate::media;
use crate::models::{
    AppInfo, ClipboardDetectedEvent, ClipboardInspection, DataDirSubpath, QuickOpenEvent,
    QuickOpenSource, QuickWindowMode, SettingsChangedEvent, APP_NAME, EVENT_CLIPBOARD_DETECTED,
    EVENT_QUICK_OPEN, EVENT_SETTINGS_CHANGED,
};
use crate::state::AppState;
use crate::storage;

const ALLOWED_MEDIA_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "mp4", "mov", "webm"];

fn validate_window_label(label: &str) -> AppResult<&str> {
    let trimmed = label.trim();
    match trimmed {
        "main" | "quick" | "dropzone" => Ok(trimmed),
        _ => Err(AppError::validation(
            "不支持的窗口标识，仅允许操作 main、quick 或 dropzone 窗口。",
        )),
    }
}

/// Validates and normalizes an external browser URL, strictly permitting only `http://` and `https://`.
pub fn validate_external_http_url(raw_url: &str) -> AppResult<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("外部链接不能为空。"));
    }
    if trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return Err(AppError::validation("外部链接包含非法控制字符或长度超限。"));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::validation("外部链接格式无效，请输入合法的 http:// 或 https:// 网址。"))?;

    match parsed.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(AppError::validation(
                "出于安全限制，仅允许在浏览器中打开 http:// 或 https:// 链接。",
            ));
        }
    }

    if parsed.host_str().is_none() {
        return Err(AppError::validation("外部链接缺少有效的主机域名。"));
    }

    Ok(parsed.as_str().to_string())
}

fn is_supported_media_file_path(raw: &str) -> Option<String> {
    let unquoted = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if unquoted.is_empty()
        || unquoted.contains('\n')
        || unquoted.contains('\r')
        || unquoted.len() > 1024
    {
        return None;
    }

    let path = Path::new(unquoted);
    let ext = path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)?;

    if !ALLOWED_MEDIA_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }

    if path.is_file() {
        Some(unquoted.to_string())
    } else {
        None
    }
}

fn looks_like_reverse_json_candidate(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < 12 || !trimmed.contains('{') || !trimmed.contains('}') {
        return false;
    }
    const MARKERS: &[&str] = &[
        "\"promptEn\"",
        "\"prompt_en\"",
        "\"promptZh\"",
        "\"prompt_zh\"",
        "\"negativePrompt\"",
        "\"negative_prompt\"",
        "\"structuredTags\"",
        "\"structured_tags\"",
        "\"targetPresets\"",
        "\"target_presets\"",
    ];
    MARKERS.iter().any(|marker| trimmed.contains(marker))
}

fn build_text_preview(raw: &str) -> Option<String> {
    let compact = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        return None;
    }
    const MAX_PREVIEW: usize = 160;
    if compact.chars().count() > MAX_PREVIEW {
        let truncated: String = compact.chars().take(MAX_PREVIEW - 3).collect();
        Some(format!("{truncated}..."))
    } else {
        Some(compact)
    }
}

/// Computes a fast deterministic 64-bit FNV-1a fingerprint for clipboard RGBA image bytes.
fn compute_clipboard_image_hash(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in width.to_le_bytes().into_iter().chain(height.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    // Sample stride for very large screenshots so hashing stays sub-millisecond
    let step = (rgba.len() / 65_536).max(1);
    for &byte in rgba.iter().step_by(step) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{width}x{height}:{hash:016x}")
}

/// Inspects the OS clipboard without failing on empty/unsupported clipboard formats.
pub fn inspect_clipboard_best_effort(app: &AppHandle) -> ClipboardInspection {
    let mut inspection = ClipboardInspection::default();

    if let Ok(img) = app.clipboard().read_image() {
        if img.width() > 0 && img.height() > 0 {
            inspection.has_image = true;
            inspection.image_hash = Some(compute_clipboard_image_hash(
                img.width(),
                img.height(),
                img.rgba(),
            ));
        }
    }

    if let Ok(raw_text) = app.clipboard().read_text() {
        if !raw_text.trim().is_empty() {
            inspection.media_file_path = is_supported_media_file_path(&raw_text);
            inspection.has_json_candidate = looks_like_reverse_json_candidate(&raw_text);
            inspection.text_preview = build_text_preview(&raw_text);
        }
    }

    inspection
}

/// Sends a sanitized native desktop notification (best-effort; never panics or leaks secrets).
pub fn send_desktop_notification(app: &AppHandle, title: &str, body: &str) {
    let clean_title = sanitize_sensitive_text(title);
    let clean_body = sanitize_sensitive_text(body);
    let final_title = if clean_title.is_empty() {
        APP_NAME.to_string()
    } else {
        clean_title
    };

    if let Err(err) = app
        .notification()
        .builder()
        .title(&final_title)
        .body(&clean_body)
        .show()
    {
        tracing::warn!(
            "Failed to display desktop notification: {}",
            sanitize_sensitive_text(&err.to_string())
        );
    }
}

fn open_directory_in_os(dir: &Path) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|err| {
                AppError::storage("无法在 Windows 资源管理器中打开该目录。")
                    .with_details(err.to_string())
            })?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(dir).spawn().map_err(|err| {
            AppError::storage("无法在访达中打开该目录。").with_details(err.to_string())
        })?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(dir).spawn().map_err(|err| {
            AppError::storage("无法在系统文件管理器中打开该目录。").with_details(err.to_string())
        })?;
        Ok(())
    }
}

fn reveal_file_in_os(file_path: &Path) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        // Pass `/select,<path>` as a single argument directly to explorer.exe (strictly no `cmd /C`).
        let select_arg = format!("/select,{}", file_path.display());
        Command::new("explorer.exe")
            .arg(select_arg)
            .spawn()
            .map_err(|err| {
                AppError::storage("无法在 Windows 资源管理器中定位该文件。")
                    .with_details(err.to_string())
            })?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(file_path)
            .spawn()
            .map_err(|err| {
                AppError::storage("无法在访达中定位该文件。").with_details(err.to_string())
            })?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = file_path.parent().unwrap_or(file_path);
        Command::new("xdg-open").arg(target).spawn().map_err(|err| {
            AppError::storage("无法在系统文件管理器中打开文件所在目录。")
                .with_details(err.to_string())
        })?;
        Ok(())
    }
}

fn open_url_in_default_browser(valid_url: &str) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        // Invoke url.dll directly via discrete argv (strictly NEVER `cmd /C start`).
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", valid_url])
            .spawn()
            .map_err(|err| {
                AppError::internal(format!("无法启动系统默认浏览器打开链接: {err}"))
            })?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(valid_url).spawn().map_err(|err| {
            AppError::internal(format!("无法启动系统默认浏览器打开链接: {err}"))
        })?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(valid_url)
            .spawn()
            .map_err(|err| {
                AppError::internal(format!("无法启动系统默认浏览器打开链接: {err}"))
            })?;
        Ok(())
    }
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    let ffmpeg_status = match state.cached_ffmpeg_status() {
        Some(cached) => cached,
        None => {
            let custom_path = state
                .with_db(db::get_app_settings)
                .ok()
                .and_then(|s| s.ffmpeg_custom_path);
            let probed = media::probe_ffmpeg_status(custom_path.as_deref(), false);
            state.set_cached_ffmpeg_status(probed.clone());
            probed
        }
    };

    Ok(AppInfo {
        app_name: APP_NAME.to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: state.data_dir.to_string_lossy().into_owned(),
        db_path: state.db_path.to_string_lossy().into_owned(),
        media_dir: state.media_dir.to_string_lossy().into_owned(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        ffmpeg_status,
    })
}

#[tauri::command]
pub fn show_window(
    app: AppHandle,
    label: String,
    focus: Option<bool>,
    mode: Option<QuickWindowMode>,
) -> AppResult<()> {
    let valid_label = validate_window_label(&label)?;
    let window = app
        .get_webview_window(valid_label)
        .ok_or_else(|| AppError::not_found("未找到对应的应用窗口。"))?;

    let _ = window.unminimize();
    window
        .show()
        .map_err(|err| AppError::internal(format!("显示窗口失败: {err}")))?;

    if focus.unwrap_or(true) {
        let _ = window.set_focus();
    }

    if valid_label == "quick" {
        let clipboard_hint = inspect_clipboard_best_effort(&app);
        let payload = QuickOpenEvent {
            source: QuickOpenSource::Command,
            mode: mode.unwrap_or_default(),
            clipboard_hint: Some(clipboard_hint),
        };
        let _ = app.emit(EVENT_QUICK_OPEN, payload);
    }

    Ok(())
}

#[tauri::command]
pub fn hide_window(app: AppHandle, label: String) -> AppResult<()> {
    let valid_label = validate_window_label(&label)?;
    let window = app
        .get_webview_window(valid_label)
        .ok_or_else(|| AppError::not_found("未找到对应的应用窗口。"))?;

    window
        .hide()
        .map_err(|err| AppError::internal(format!("隐藏窗口失败: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn open_data_dir(
    state: State<'_, AppState>,
    subpath: Option<DataDirSubpath>,
) -> AppResult<()> {
    let target_dir = storage::resolve_data_subdir(&state, subpath)?;
    open_directory_in_os(&target_dir)
}

#[tauri::command]
pub fn reveal_media_in_explorer(
    state: State<'_, AppState>,
    media_path: String,
) -> AppResult<()> {
    let resolved = storage::resolve_media_path(&state, &media_path)?;
    if !resolved.exists() {
        return Err(AppError::not_found("目标媒体文件不存在，可能已被移动或删除。"));
    }
    reveal_file_in_os(&resolved)
}

#[tauri::command]
pub fn check_clipboard_media(app: AppHandle) -> AppResult<ClipboardInspection> {
    let inspection = inspect_clipboard_best_effort(&app);

    if inspection.has_image
        || inspection.media_file_path.is_some()
        || inspection.has_json_candidate
    {
        let event_payload = ClipboardDetectedEvent {
            has_image: inspection.has_image,
            has_media_path: inspection.media_file_path.is_some(),
            has_json_candidate: inspection.has_json_candidate,
            preview_text: inspection.text_preview.clone(),
        };
        let _ = app.emit(EVENT_CLIPBOARD_DETECTED, event_payload);
    }

    Ok(inspection)
}

#[tauri::command]
pub fn open_external_url(url: String) -> AppResult<()> {
    let safe_url = validate_external_http_url(&url)?;
    open_url_in_default_browser(&safe_url)
}

#[tauri::command]
pub fn set_dropzone_visible(
    app: AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> AppResult<bool> {
    let actual_visible = crate::set_dropzone_window_visible(&app, visible);

    let mut settings = state.with_db(db::get_app_settings)?;
    settings.dropzone_enabled = actual_visible;
    let saved = state.with_db(|conn| db::save_app_settings(conn, &settings))?;

    let _ = app.emit(
        EVENT_SETTINGS_CHANGED,
        SettingsChangedEvent {
            theme: saved.theme,
            global_shortcut: saved.global_shortcut,
            minimize_to_tray_on_close: saved.minimize_to_tray_on_close,
            dropzone_enabled: saved.dropzone_enabled,
            ui_mode: saved.ui_mode,
        },
    );

    Ok(actual_visible)
}

#[tauri::command]
pub fn get_dropzone_visible(app: AppHandle) -> AppResult<bool> {
    let visible = app
        .get_webview_window("dropzone")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    Ok(visible)
}
