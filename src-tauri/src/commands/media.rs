//! Media import, FFmpeg probing, and video preprocessing Tauri commands.
//! Owned by `rust-media`.

use std::path::PathBuf;

use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::media;
use crate::models::{
    FfmpegStatus, ImportMediaFilePayload, MediaInfo, PreprocessVideoPayload, VideoPreprocessResult,
};
use crate::state::AppState;

/// RAII guard that ensures a registered cancellation token is cleaned up when a command finishes.
struct CancellationGuard<'a> {
    state: &'a AppState,
    request_id: String,
}

impl Drop for CancellationGuard<'_> {
    fn drop(&mut self) {
        self.state.remove_cancellation(&self.request_id);
    }
}

#[tauri::command]
pub async fn probe_ffmpeg(
    state: State<'_, AppState>,
    force_refresh: Option<bool>,
) -> AppResult<FfmpegStatus> {
    let force = force_refresh.unwrap_or(false);
    let custom_path = state
        .with_db(db::get_app_settings)
        .ok()
        .and_then(|s| s.ffmpeg_custom_path);

    let status = tokio::task::spawn_blocking(move || {
        media::probe_ffmpeg_status(custom_path.as_deref(), force)
    })
    .await
    .map_err(|err| AppError::internal(format!("FFmpeg 探测任务异常中断: {err}")))?;

    state.set_cached_ffmpeg_status(status.clone());
    Ok(status)
}

#[tauri::command]
pub async fn import_media_file(
    state: State<'_, AppState>,
    payload: ImportMediaFilePayload,
) -> AppResult<MediaInfo> {
    media::import_media_file_internal(&state, &payload).await
}

#[tauri::command]
pub async fn import_media_from_clipboard(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<MediaInfo> {
    // Extract raw RGBA data synchronously before `.await` so `tauri::image::Image` is never held across an await point
    let rgba_payload = app.clipboard().read_image().ok().map(|clip_image| {
        (
            clip_image.width(),
            clip_image.height(),
            clip_image.rgba().to_vec(),
        )
    });

    if let Some((width, height, rgba)) = rgba_payload {
        let png_bytes =
            tokio::task::spawn_blocking(move || media::encode_rgba_to_png(width, height, &rgba))
                .await
                .map_err(|err| AppError::internal(format!("剪贴板图片编码任务异常中断: {err}")))??;

        return media::import_image_bytes_internal(&state, &png_bytes, "clipboard.png");
    }

    // Fallback: if clipboard contains a local file path to a supported image/video, import it
    let file_candidate = app.clipboard().read_text().ok().and_then(|text| {
        let candidate = text.trim().trim_matches('"').trim();
        if candidate.is_empty() || candidate.contains('\n') || candidate.contains('\r') {
            return None;
        }
        let path = PathBuf::from(candidate);
        path.is_file().then(|| candidate.to_string())
    });

    if let Some(source_path) = file_candidate {
        return media::import_media_file_internal(
            &state,
            &ImportMediaFilePayload { source_path },
        )
        .await;
    }

    Err(AppError::clipboard(
        "剪贴板中未检测到可用图片，请先截图或复制图片（或本地媒体路径）后重试。",
    ))
}

#[tauri::command]
pub async fn preprocess_video(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: PreprocessVideoPayload,
) -> AppResult<VideoPreprocessResult> {
    let request_id = payload
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("media-{}", uuid::Uuid::new_v4()));

    let cancel_token = state.register_cancellation(&request_id);
    let _guard = CancellationGuard {
        state: &state,
        request_id: request_id.clone(),
    };

    let normalized_payload = PreprocessVideoPayload {
        request_id: Some(request_id),
        media_path: payload.media_path,
        max_keyframes: payload.max_keyframes,
        generate_contact_sheet: payload.generate_contact_sheet,
    };

    media::preprocess_video_with_cancel(Some(&app), &state, &normalized_payload, Some(cancel_token))
        .await
}

#[tauri::command]
pub fn inspect_media(state: State<'_, AppState>, media_path: String) -> AppResult<MediaInfo> {
    media::inspect_media_internal(&state, &media_path)
}
