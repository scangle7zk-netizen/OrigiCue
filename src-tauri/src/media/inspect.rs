//! Media file validation (magic bytes + extension + size/duration limits),
//! safe local import (images, videos, clipboard RGBA/PNG), and metadata inspection.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};

use crate::db;
use crate::error::{AppError, AppResult, sanitize_sensitive_text};
use crate::media::ffmpeg::{
    FFMPEG_INSTALL_GUIDANCE, VideoProbeMetadata, probe_ffmpeg_status, probe_video_metadata,
    probe_video_metadata_async, run_command_cancellable,
};
use crate::models::{
    AppSettings, FfmpegStatus, ImportMediaFilePayload, MAX_VIDEO_DURATION_SEC, MAX_VIDEO_SIZE_MB,
    MediaInfo, MediaKind,
};
use crate::state::AppState;
use crate::storage;

const MAX_IMAGE_SIZE_BYTES: u64 = 50 * 1024 * 1024; // 50 MB safety cap for images
const MAGIC_HEADER_LEN: usize = 32;

/// Validated media format derived from magic bytes and file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectedMediaFormat {
    pub kind: MediaKind,
    pub ext: &'static str,
    pub mime: &'static str,
}

/// Loads `AppSettings` from SQLite, falling back to `AppSettings::default()` if unavailable.
pub(crate) fn load_settings_or_default(state: &AppState) -> AppSettings {
    state
        .with_db(db::get_app_settings)
        .unwrap_or_else(|_| AppSettings::default())
}

/// Resolves FFmpeg status using `AppSettings::ffmpeg_custom_path` and syncs `AppState` cache.
pub(crate) fn resolve_ffmpeg_for_state(state: &AppState, settings: &AppSettings) -> FfmpegStatus {
    let status = probe_ffmpeg_status(settings.ffmpeg_custom_path.as_deref(), false);
    state.set_cached_ffmpeg_status(status.clone());
    status
}

/// Detects and validates a supported image or video format from header magic bytes and optional extension.
pub fn detect_media_format(
    header: &[u8],
    ext_hint: Option<&str>,
) -> AppResult<DetectedMediaFormat> {
    let normalized_ext = ext_hint
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let expected_ext_kind = if let Some(ext) = normalized_ext.as_deref() {
        match ext {
            "jpg" | "jpeg" | "png" | "webp" => Some(MediaKind::Image),
            "mp4" | "mov" | "webm" => Some(MediaKind::Video),
            _ => {
                return Err(AppError::validation(
                    "不支持的媒体文件格式，图片支持 JPG / PNG / WebP，视频支持 MP4 / MOV / WebM。",
                ));
            }
        }
    } else {
        None
    };

    let detected = detect_magic_only(header, normalized_ext.as_deref()).ok_or_else(|| {
        AppError::validation(
            "无法识别的文件内容或格式不受支持（文件头校验未通过）。图片支持 JPG / PNG / WebP，视频支持 MP4 / MOV / WebM。",
        )
    })?;

    if expected_ext_kind.is_some_and(|ext_kind| ext_kind != detected.kind) {
        return Err(AppError::validation(
            "文件扩展名与实际文件头内容不匹配，请检查文件是否损坏或扩展名错误。",
        ));
    }

    Ok(detected)
}

fn detect_magic_only(header: &[u8], ext_hint: Option<&str>) -> Option<DetectedMediaFormat> {
    // JPEG: FF D8 FF
    if header.len() >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF {
        return Some(DetectedMediaFormat {
            kind: MediaKind::Image,
            ext: "jpg",
            mime: "image/jpeg",
        });
    }

    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if header.len() >= 8 && header[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(DetectedMediaFormat {
            kind: MediaKind::Image,
            ext: "png",
            mime: "image/png",
        });
    }

    // WebP: RIFF....WEBP
    if header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return Some(DetectedMediaFormat {
            kind: MediaKind::Image,
            ext: "webp",
            mime: "image/webp",
        });
    }

    // WebM (EBML): 1A 45 DF A3
    if header.len() >= 4 && header[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        if matches!(ext_hint, None | Some("webm")) {
            return Some(DetectedMediaFormat {
                kind: MediaKind::Video,
                ext: "webm",
                mime: "video/webm",
            });
        }
        return None;
    }

    // ISO BMFF (MP4 / QuickTime MOV): ....ftyp<brand>
    if header.len() >= 12 && &header[4..8] == b"ftyp" {
        let brand = &header[8..12];
        // Explicitly reject HEIF / AVIF image containers that also use ISO BMFF `ftyp`
        let is_image_bmff = matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"avif" | b"avis"
        );
        if is_image_bmff {
            return None;
        }
        if brand == b"qt  " || matches!(ext_hint, Some("mov")) {
            return Some(DetectedMediaFormat {
                kind: MediaKind::Video,
                ext: "mov",
                mime: "video/quicktime",
            });
        }
        if matches!(ext_hint, None | Some("mp4")) {
            return Some(DetectedMediaFormat {
                kind: MediaKind::Video,
                ext: "mp4",
                mime: "video/mp4",
            });
        }
        return None;
    }

    // Legacy QuickTime MOV without leading `ftyp` atom
    if header.len() >= 8
        && matches!(
            &header[4..8],
            b"moov" | b"mdat" | b"wide" | b"free" | b"skip" | b"pnot"
        )
        && matches!(ext_hint, Some("mov"))
    {
        return Some(DetectedMediaFormat {
            kind: MediaKind::Video,
            ext: "mov",
            mime: "video/quicktime",
        });
    }

    None
}

fn read_file_magic(path: &Path) -> AppResult<Vec<u8>> {
    let mut file = File::open(path).map_err(|err| {
        AppError::not_found("无法打开所选媒体文件，请确认文件存在且具有读取权限。")
            .with_details(err.to_string())
    })?;
    let mut buf = [0u8; MAGIC_HEADER_LEN];
    let n = file.read(&mut buf)?;
    Ok(buf[..n].to_vec())
}

pub(crate) fn validate_size_limit(
    kind: MediaKind,
    size_bytes: u64,
    settings: &AppSettings,
) -> AppResult<()> {
    if size_bytes == 0 {
        return Err(AppError::validation("媒体文件为空（0 字节），无法导入。"));
    }

    match kind {
        MediaKind::Image => {
            if size_bytes > MAX_IMAGE_SIZE_BYTES {
                let actual_mb = (size_bytes as f64) / (1024.0 * 1024.0);
                return Err(AppError::media_limit(format!(
                    "图片文件大小为 {actual_mb:.1} MB，超出上限（50 MB），请压缩后重试。"
                )));
            }
        }
        MediaKind::Video => {
            let max_mb = if settings.max_video_size_mb == 0 {
                MAX_VIDEO_SIZE_MB
            } else {
                settings.max_video_size_mb
            };
            let max_bytes = u64::from(max_mb) * 1024 * 1024;
            if size_bytes > max_bytes {
                let actual_mb = (size_bytes as f64) / (1024.0 * 1024.0);
                return Err(AppError::media_limit(format!(
                    "视频文件大小为 {actual_mb:.1} MB，超出当前上限（{max_mb} MB），请压缩素材或在设置中调整限制。"
                )));
            }
        }
    }

    Ok(())
}

pub(crate) fn validate_video_duration_limit(
    duration_sec: Option<f64>,
    settings: &AppSettings,
) -> AppResult<()> {
    let Some(dur) = duration_sec else {
        return Ok(());
    };
    let max_sec = if settings.max_video_duration_sec == 0 {
        MAX_VIDEO_DURATION_SEC
    } else {
        settings.max_video_duration_sec
    };
    if dur > f64::from(max_sec) {
        return Err(AppError::media_limit(format!(
            "视频时长为 {dur:.1} 秒，超出当前上限（{max_sec} 秒），请裁剪片段或在设置中调整限制。"
        )));
    }
    Ok(())
}

/// Encodes raw RGBA8888 pixels into PNG bytes in memory.
pub fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> AppResult<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err(AppError::clipboard(
            "剪贴板图片尺寸无效（宽或高为 0），请重新截图或复制。",
        ));
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| AppError::media_failed("剪贴板图片分辨率过大，超出内存安全上限。"))?;
    if rgba.len() != expected_len {
        return Err(AppError::clipboard(
            "剪贴板图片像素数据不完整，请重新截图或复制后重试。",
        ));
    }

    let img = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| AppError::media_failed("无法构造剪贴板 RGBA 图像缓冲区。"))?;
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|err| {
            AppError::media_failed("将剪贴板图片编码为 PNG 失败。").with_details(err.to_string())
        })?;
    Ok(cursor.into_inner())
}

/// Validates an external user-selected source file path before reading or importing.
/// Rejects empty paths, NUL bytes, parent directory traversal (`..`), and Windows device prefixes (`\\.\` / `\\?\`).
pub fn validate_import_source_path(raw: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("请提供有效的本地媒体文件路径。"));
    }
    if trimmed.contains('\0') {
        return Err(AppError::validation("文件路径包含非法空字符，已拒绝导入。"));
    }
    let normalized_prefix = trimmed.replace('/', "\\");
    if normalized_prefix.starts_with(r"\\.\") || normalized_prefix.starts_with(r"\\?\") {
        return Err(AppError::validation(
            "不支持从 Windows 设备路径导入媒体文件，请选择常规本地文件。",
        ));
    }
    let path = PathBuf::from(trimmed);
    if path
        .components()
        .any(|comp| matches!(comp, Component::ParentDir))
    {
        return Err(AppError::validation(
            "文件路径不允许包含上级目录跳转（..），请选择明确的本地文件路径。",
        ));
    }
    Ok(path)
}

fn persist_media_asset_best_effort(state: &AppState, info: &MediaInfo) {
    if let Err(err) = state.with_db(|conn| db::record_media_asset(conn, info)) {
        tracing::warn!(
            "Failed to index imported media asset in SQLite: {}",
            sanitize_sensitive_text(&err.to_string())
        );
    }
}

/// Imports a user-selected local image or video file into `media/` with strict magic/size/duration validation.
pub async fn import_media_file_internal(
    state: &AppState,
    payload: &ImportMediaFilePayload,
) -> AppResult<MediaInfo> {
    let source_path = validate_import_source_path(&payload.source_path)?;
    let metadata = std::fs::metadata(&source_path).map_err(|err| {
        AppError::not_found("所选媒体文件不存在或无法访问。").with_details(err.to_string())
    })?;
    if !metadata.is_file() {
        return Err(AppError::validation("所选路径不是有效文件，请选择图片或视频文件。"));
    }

    let size_bytes = metadata.len();
    let original_filename = source_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "media".to_string());
    let ext_hint = source_path.extension().and_then(|e| e.to_str());

    let magic = read_file_magic(&source_path)?;
    let format = detect_media_format(&magic, ext_hint)?;
    let settings = load_settings_or_default(state);
    validate_size_limit(format.kind, size_bytes, &settings)?;

    match format.kind {
        MediaKind::Image => {
            // Verify image is decodable and extract dimensions before copying
            let (width, height) = read_image_dimensions_from_path(&source_path)?;
            let (relative_path, abs_path) = storage::copy_file_to_media(state, &source_path, format.ext)?;
            let abs_str = abs_path.to_string_lossy().to_string();
            let info = MediaInfo {
                media_kind: MediaKind::Image,
                relative_path: relative_path.clone(),
                absolute_path: abs_str.clone(),
                thumbnail_relative_path: Some(relative_path),
                thumbnail_absolute_path: Some(abs_str),
                original_filename,
                mime_type: format.mime.to_string(),
                size_bytes,
                width: Some(width),
                height: Some(height),
                duration_sec: None,
                ffmpeg_used: false,
                notice: None,
            };
            persist_media_asset_best_effort(state, &info);
            Ok(info)
        }
        MediaKind::Video => {
            let ffmpeg_status = resolve_ffmpeg_for_state(state, &settings);
            let mut probe_meta: Option<VideoProbeMetadata> = None;
            let mut ffmpeg_used = false;
            let mut notice: Option<String> = None;

            if let Some(ffprobe_str) = ffmpeg_status
                .ffprobe_path
                .as_deref()
                .filter(|_| ffmpeg_status.available)
            {
                match probe_video_metadata_async(Path::new(ffprobe_str), &source_path, None).await {
                    Ok(meta) => {
                        // Reject over-duration videos BEFORE copying into local storage
                        validate_video_duration_limit(meta.duration_sec, &settings)?;
                        probe_meta = Some(meta);
                        ffmpeg_used = true;
                    }
                    Err(err) => {
                        if err.code == crate::error::ErrorCode::MediaLimitExceeded {
                            return Err(err);
                        }
                        tracing::warn!(
                            "ffprobe inspection failed during import: {}",
                            sanitize_sensitive_text(&err.to_string())
                        );
                        return Err(err);
                    }
                }
            } else {
                notice = Some(FFMPEG_INSTALL_GUIDANCE.to_string());
            }

            let (relative_path, abs_path) =
                storage::copy_file_to_media(state, &source_path, format.ext)?;
            let abs_str = abs_path.to_string_lossy().to_string();

            let (thumb_rel, thumb_abs) = if let Some(ffmpeg_str) = ffmpeg_status
                .ffmpeg_path
                .as_deref()
                .filter(|_| ffmpeg_status.available)
            {
                let duration_hint = probe_meta.as_ref().and_then(|m| m.duration_sec);
                match extract_video_cover_to_media(
                    state,
                    Path::new(ffmpeg_str),
                    &abs_path,
                    duration_hint,
                )
                .await
                {
                    Some((rel, abs)) => {
                        ffmpeg_used = true;
                        (Some(rel), Some(abs.to_string_lossy().to_string()))
                    }
                    None => (None, None),
                }
            } else {
                (None, None)
            };

            let info = MediaInfo {
                media_kind: MediaKind::Video,
                relative_path,
                absolute_path: abs_str,
                thumbnail_relative_path: thumb_rel,
                thumbnail_absolute_path: thumb_abs,
                original_filename,
                mime_type: format.mime.to_string(),
                size_bytes,
                width: probe_meta.as_ref().and_then(|m| m.width),
                height: probe_meta.as_ref().and_then(|m| m.height),
                duration_sec: probe_meta.as_ref().and_then(|m| m.duration_sec),
                ffmpeg_used,
                notice,
            };
            persist_media_asset_best_effort(state, &info);
            Ok(info)
        }
    }
}

/// Saves raw RGBA8888 pixels (e.g. from the system clipboard) as a local PNG in `media/`.
pub fn import_rgba_image_internal(
    state: &AppState,
    width: u32,
    height: u32,
    rgba: &[u8],
    original_filename: &str,
) -> AppResult<MediaInfo> {
    let png_bytes = encode_rgba_to_png(width, height, rgba)?;
    import_image_bytes_internal(state, &png_bytes, original_filename)
}

/// Validates and saves encoded image bytes (PNG / JPEG / WebP) into `media/`.
pub fn import_image_bytes_internal(
    state: &AppState,
    bytes: &[u8],
    original_filename: &str,
) -> AppResult<MediaInfo> {
    let settings = load_settings_or_default(state);
    let size_bytes = bytes.len() as u64;
    validate_size_limit(MediaKind::Image, size_bytes, &settings)?;

    let header_len = bytes.len().min(MAGIC_HEADER_LEN);
    let format = detect_media_format(&bytes[..header_len], None)?;
    if format.kind != MediaKind::Image {
        return Err(AppError::validation("仅支持导入图片字节数据（PNG / JPG / WebP）。"));
    }

    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|err| {
            AppError::media_failed("识别图片字节格式失败。").with_details(err.to_string())
        })?;
    let (width, height) = reader.into_dimensions().map_err(|err| {
        AppError::media_failed("解析图片分辨率失败，请确认图片未损坏。")
            .with_details(err.to_string())
    })?;

    let (relative_path, abs_path) = storage::save_bytes_to_media(state, bytes, format.ext)?;
    let abs_str = abs_path.to_string_lossy().to_string();

    let info = MediaInfo {
        media_kind: MediaKind::Image,
        relative_path: relative_path.clone(),
        absolute_path: abs_str.clone(),
        thumbnail_relative_path: Some(relative_path),
        thumbnail_absolute_path: Some(abs_str),
        original_filename: original_filename.to_string(),
        mime_type: format.mime.to_string(),
        size_bytes,
        width: Some(width),
        height: Some(height),
        duration_sec: None,
        ffmpeg_used: false,
        notice: None,
    };
    persist_media_asset_best_effort(state, &info);
    Ok(info)
}

/// Inspects an already-imported relative `mediaPath` (validated via `storage::resolve_media_path`),
/// hydrating persisted metadata (such as extracted video thumbnails) from `media_assets` when available.
pub fn inspect_media_internal(state: &AppState, media_path: &str) -> AppResult<MediaInfo> {
    let abs_path = storage::resolve_media_path(state, media_path)?;
    let metadata = std::fs::metadata(&abs_path).map_err(|err| {
        AppError::not_found("媒体文件不存在，可能已被移动或清理。").with_details(err.to_string())
    })?;
    if !metadata.is_file() {
        return Err(AppError::validation("指定媒体路径不是有效文件。"));
    }

    let size_bytes = metadata.len();
    let fallback_filename = abs_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "media".to_string());
    let ext_hint = abs_path.extension().and_then(|e| e.to_str());
    let magic = read_file_magic(&abs_path)?;
    let format = detect_media_format(&magic, ext_hint)?;

    let relative_path = storage::to_relative_path(state, &abs_path)
        .unwrap_or_else(|_| media_path.replace('\\', "/"));
    let abs_str = abs_path.to_string_lossy().to_string();

    let indexed = state
        .with_db(|conn| db::get_media_asset_by_path(conn, state, &relative_path))
        .ok()
        .flatten();
    let original_filename = indexed
        .as_ref()
        .map(|m| m.original_filename.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or(fallback_filename);

    match format.kind {
        MediaKind::Image => {
            let (width, height) = read_image_dimensions_from_path(&abs_path)?;
            Ok(MediaInfo {
                media_kind: MediaKind::Image,
                relative_path: relative_path.clone(),
                absolute_path: abs_str.clone(),
                thumbnail_relative_path: Some(relative_path),
                thumbnail_absolute_path: Some(abs_str),
                original_filename,
                mime_type: format.mime.to_string(),
                size_bytes,
                width: Some(width),
                height: Some(height),
                duration_sec: None,
                ffmpeg_used: false,
                notice: None,
            })
        }
        MediaKind::Video => {
            let settings = load_settings_or_default(state);
            let ffmpeg_status = resolve_ffmpeg_for_state(state, &settings);

            let (thumb_rel, thumb_abs) = indexed
                .as_ref()
                .and_then(|m| m.thumbnail_relative_path.as_deref())
                .and_then(|rel| {
                    let resolved = storage::resolve_media_path(state, rel).ok()?;
                    resolved
                        .is_file()
                        .then(|| (rel.to_string(), resolved.to_string_lossy().to_string()))
                })
                .map_or((None, None), |(rel, abs)| (Some(rel), Some(abs)));

            let (width, height, duration_sec, ffmpeg_used, notice) =
                if let Some(ffprobe_str) = ffmpeg_status
                    .ffprobe_path
                    .as_deref()
                    .filter(|_| ffmpeg_status.available)
                {
                    match probe_video_metadata(Path::new(ffprobe_str), &abs_path) {
                        Ok(meta) => (meta.width, meta.height, meta.duration_sec, true, None),
                        Err(err) => (
                            indexed.as_ref().and_then(|m| m.width),
                            indexed.as_ref().and_then(|m| m.height),
                            indexed.as_ref().and_then(|m| m.duration_sec),
                            false,
                            Some(format!("ffprobe 解析视频信息失败：{}", err.message)),
                        ),
                    }
                } else {
                    (
                        indexed.as_ref().and_then(|m| m.width),
                        indexed.as_ref().and_then(|m| m.height),
                        indexed.as_ref().and_then(|m| m.duration_sec),
                        false,
                        Some(FFMPEG_INSTALL_GUIDANCE.to_string()),
                    )
                };

            Ok(MediaInfo {
                media_kind: MediaKind::Video,
                relative_path,
                absolute_path: abs_str,
                thumbnail_relative_path: thumb_rel,
                thumbnail_absolute_path: thumb_abs,
                original_filename,
                mime_type: format.mime.to_string(),
                size_bytes,
                width,
                height,
                duration_sec,
                ffmpeg_used,
                notice,
            })
        }
    }
}

fn read_image_dimensions_from_path(path: &Path) -> AppResult<(u32, u32)> {
    let reader = ImageReader::open(path)
        .map_err(|err| {
            AppError::media_failed("读取图片文件失败。").with_details(err.to_string())
        })?
        .with_guessed_format()
        .map_err(|err| {
            AppError::media_failed("识别图片格式失败，请确认图片未损坏。")
                .with_details(err.to_string())
        })?;
    reader.into_dimensions().map_err(|err| {
        AppError::media_failed("无法解析图片尺寸，文件可能已损坏。").with_details(err.to_string())
    })
}

async fn extract_video_cover_to_media(
    state: &AppState,
    ffmpeg_path: &Path,
    video_path: &Path,
    duration_sec: Option<f64>,
) -> Option<(String, PathBuf)> {
    let tmp_dir = storage::create_cache_subdir(state, "thumb").ok()?;
    let seek_sec = match duration_sec {
        Some(d) if d.is_finite() && d > 1.0 => (d * 0.1).min(1.5),
        _ => 0.0,
    };

    let tmp_cover = tmp_dir.join("cover.jpg");
    let ts_str = format!("{seek_sec:.3}");
    let args: Vec<&OsStr> = vec![
        OsStr::new("-hide_banner"),
        OsStr::new("-loglevel"),
        OsStr::new("error"),
        OsStr::new("-n"),
        OsStr::new("-ss"),
        OsStr::new(&ts_str),
        OsStr::new("-i"),
        video_path.as_os_str(),
        OsStr::new("-frames:v"),
        OsStr::new("1"),
        OsStr::new("-vf"),
        OsStr::new("scale='min(960,iw)':-2"),
        OsStr::new("-q:v"),
        OsStr::new("3"),
        tmp_cover.as_os_str(),
    ];

    let mut extracted_path = if run_command_cancellable(
        ffmpeg_path,
        args,
        Duration::from_secs(20),
        None,
    )
    .await
    .map(|o| o.status.success())
    .unwrap_or(false)
        && tmp_cover.is_file()
    {
        Some(tmp_cover)
    } else {
        None
    };

    // Fallback to frame at 0.0s if seeking missed
    if extracted_path.is_none() && seek_sec > 0.0 {
        let fallback_cover = tmp_dir.join("cover_0.jpg");
        let fallback_args: Vec<&OsStr> = vec![
            OsStr::new("-hide_banner"),
            OsStr::new("-loglevel"),
            OsStr::new("error"),
            OsStr::new("-n"),
            OsStr::new("-ss"),
            OsStr::new("0.000"),
            OsStr::new("-i"),
            video_path.as_os_str(),
            OsStr::new("-frames:v"),
            OsStr::new("1"),
            OsStr::new("-vf"),
            OsStr::new("scale='min(960,iw)':-2"),
            OsStr::new("-q:v"),
            OsStr::new("3"),
            fallback_cover.as_os_str(),
        ];
        if run_command_cancellable(ffmpeg_path, fallback_args, Duration::from_secs(20), None)
            .await
            .map(|o| o.status.success())
            .unwrap_or(false)
            && fallback_cover.is_file()
        {
            extracted_path = Some(fallback_cover);
        }
    }

    let saved = extracted_path.and_then(|cover_path| {
        let bytes = std::fs::read(&cover_path).ok()?;
        if bytes.is_empty() {
            return None;
        }
        storage::save_bytes_to_media(state, &bytes, "jpg").ok()
    });

    let _ = std::fs::remove_dir_all(&tmp_dir);
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_image_and_video_magic() {
        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        let fmt = detect_media_format(&png, Some("png")).expect("png");
        assert_eq!(fmt.kind, MediaKind::Image);
        assert_eq!(fmt.ext, "png");

        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0];
        let fmt = detect_media_format(&jpg, Some("jpeg")).expect("jpeg");
        assert_eq!(fmt.kind, MediaKind::Image);
        assert_eq!(fmt.ext, "jpg");

        let webp = b"RIFF\x24\x00\x00\x00WEBP";
        let fmt = detect_media_format(webp, Some("webp")).expect("webp");
        assert_eq!(fmt.kind, MediaKind::Image);
        assert_eq!(fmt.mime, "image/webp");

        let mp4 = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00";
        let fmt = detect_media_format(mp4, Some("mp4")).expect("mp4");
        assert_eq!(fmt.kind, MediaKind::Video);
        assert_eq!(fmt.mime, "video/mp4");

        let mov = b"\x00\x00\x00\x14ftypqt  \x00\x00\x00\x00";
        let fmt = detect_media_format(mov, Some("mov")).expect("mov");
        assert_eq!(fmt.kind, MediaKind::Video);
        assert_eq!(fmt.ext, "mov");

        let webm = [0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42];
        let fmt = detect_media_format(&webm, Some("webm")).expect("webm");
        assert_eq!(fmt.kind, MediaKind::Video);
        assert_eq!(fmt.ext, "webm");
    }

    #[test]
    fn rejects_unsupported_or_spoofed_magic() {
        let heic = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00";
        assert!(detect_media_format(heic, Some("mp4")).is_err());

        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        assert!(detect_media_format(&png, Some("mp4")).is_err());
        assert!(detect_media_format(b"MZ\x90\x00", Some("exe")).is_err());
    }

    #[test]
    fn encodes_rgba_buffer_to_valid_png() {
        let rgba = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        let png = encode_rgba_to_png(2, 2, &rgba).expect("encode png");
        assert_eq!(&png[..8], &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
    }

    #[test]
    fn rejects_unsafe_import_source_paths() {
        assert!(validate_import_source_path("").is_err());
        assert!(validate_import_source_path("C:\\tmp\\a\0b.png").is_err());
        assert!(validate_import_source_path(r"\\.\PhysicalDrive0").is_err());
        assert!(validate_import_source_path(r"\\?\C:\Windows\win.ini").is_err());
        assert!(validate_import_source_path(r"C:\Users\demo\..\secret.png").is_err());
        assert!(validate_import_source_path(r"C:\Users\demo\sample.png").is_ok());
    }
}
