//! Video preprocessing pipeline:
//! 1. `ffprobe` metadata probe & duration/size validation
//! 2. Cover frame extraction
//! 3. Scene-change detection (`select='gt(scene,0.3)',showinfo`) + automatic uniform backfill
//!    (if <4 frames) or uniform downsampling (if >target, capped at 4–9 keyframes)
//! 4. Pure-Rust PNG contact sheet generation with `#N mm:ss` badges
//! 5. Real-time `origicue://media-progress` events and cooperative cancellation checks

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult, sanitize_sensitive_text};
use crate::media::contact_sheet::{ContactSheetFrame, render_contact_sheet};
use crate::media::ffmpeg::{
    FFMPEG_INSTALL_GUIDANCE, probe_video_metadata_async, run_command_cancellable,
};
use crate::media::inspect::{
    detect_media_format, load_settings_or_default, resolve_ffmpeg_for_state, validate_size_limit,
    validate_video_duration_limit,
};
use crate::models::{
    EVENT_MEDIA_PROGRESS, MediaKind, MediaProgressEvent, MediaProgressStage,
    PreprocessVideoPayload, VideoKeyframeItem, VideoPreprocessResult,
};
use crate::state::{AppState, CancelToken};
use crate::storage;

const MIN_KEYFRAMES: usize = 4;
const MAX_KEYFRAMES: usize = 9;
const SCENE_DETECT_FILTER: &str = "select='gt(scene,0.3)',showinfo";

fn check_cancelled(token: Option<&CancelToken>) -> AppResult<()> {
    if token.is_some_and(CancelToken::is_cancelled) {
        return Err(AppError::cancelled());
    }
    Ok(())
}

struct ProgressEmitter<'a> {
    app: Option<&'a AppHandle>,
    request_id: &'a str,
}

impl<'a> ProgressEmitter<'a> {
    fn emit(
        &self,
        stage: MediaProgressStage,
        progress: u8,
        message: impl Into<String>,
        current_frame: Option<u32>,
        total_frames: Option<u32>,
    ) {
        let Some(handle) = self.app else {
            return;
        };
        let event = MediaProgressEvent {
            request_id: self.request_id.to_string(),
            stage,
            progress: progress.min(100),
            message: message.into(),
            current_frame,
            total_frames,
        };
        let _ = handle.emit(EVENT_MEDIA_PROGRESS, event);
    }
}

struct FrameExtractContext<'a> {
    ffmpeg_path: &'a Path,
    video_path: &'a Path,
    cache_dir: &'a Path,
    cancel_token: Option<&'a CancelToken>,
}

/// Parses `pts_time:<seconds>` timestamps emitted by FFmpeg's `showinfo` filter on stderr.
pub fn parse_showinfo_pts_times(stderr: &str) -> Vec<f64> {
    static PTS_RE: OnceLock<Regex> = OnceLock::new();
    let re = PTS_RE.get_or_init(|| {
        Regex::new(r"pts_time:\s*([0-9]+(?:\.[0-9]+)?)").expect("valid pts_time regex")
    });

    re.captures_iter(stderr)
        .filter_map(|cap| cap.get(1)?.as_str().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect()
}

/// Computes the final 4–9 keyframe timestamps from detected scene cuts and total video duration.
/// - Deduplicates timestamps that are too close together.
/// - If scene cuts > `target` (clamped to `4..=9`), uniformly downsamples to `target`.
/// - If scene cuts in `4..=target`, preserves all detected scene cuts.
/// - If scene cuts < `4` (e.g. static shot), supplements with uniformly spaced timestamps up to `target`.
pub fn select_keyframe_timestamps(
    scene_pts: &[f64],
    duration_sec: Option<f64>,
    target_count: usize,
) -> Vec<f64> {
    let target = target_count.clamp(MIN_KEYFRAMES, MAX_KEYFRAMES);

    let effective_duration = duration_sec
        .filter(|d| d.is_finite() && *d > 0.0)
        .or_else(|| {
            scene_pts
                .iter()
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .reduce(f64::max)
        })
        .unwrap_or(0.0);

    if effective_duration <= 0.15 {
        return vec![0.0];
    }

    let min_gap = (effective_duration / (target as f64 * 2.5)).clamp(0.2, 1.5);

    let mut sorted_scenes: Vec<f64> = scene_pts
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= effective_duration)
        .collect();
    sorted_scenes.sort_by(f64::total_cmp);

    let mut deduped: Vec<f64> = Vec::new();
    for ts in sorted_scenes {
        if deduped
            .last()
            .map(|&prev| ts - prev >= min_gap)
            .unwrap_or(true)
        {
            deduped.push(ts);
        }
    }

    let mut chosen = if deduped.len() > target {
        // Uniform downsampling across detected scene cuts preserving start & end coverage
        let last_idx = deduped.len() - 1;
        let denom = target - 1;
        (0..target)
            .map(|i| {
                let idx = (i * last_idx) / denom;
                deduped[idx]
            })
            .collect::<Vec<_>>()
    } else if deduped.len() >= MIN_KEYFRAMES {
        deduped
    } else {
        // Fewer than 4 scene cuts: keep detected cuts and backfill uniformly up to `target`
        let mut merged = deduped;
        let backfill_gap = min_gap * 0.6;
        for k in 0..target {
            if merged.len() >= target {
                break;
            }
            let candidate = effective_duration * ((k as f64 + 0.5) / (target as f64));
            let too_close = merged
                .iter()
                .any(|&existing| (existing - candidate).abs() < backfill_gap);
            if !too_close {
                merged.push(candidate);
            }
        }

        // Second pass with relaxed spacing if very short clips still have < target frames
        if merged.len() < target {
            let denom = (target + 1) as f64;
            for k in 1..=target {
                if merged.len() >= target {
                    break;
                }
                let candidate = effective_duration * (k as f64 / denom);
                let duplicate = merged
                    .iter()
                    .any(|&existing| (existing - candidate).abs() < 0.05);
                if !duplicate {
                    merged.push(candidate);
                }
            }
        }

        merged
    };

    chosen.sort_by(f64::total_cmp);
    chosen
        .into_iter()
        .map(|t| (t.clamp(0.0, effective_duration) * 1000.0).round() / 1000.0)
        .collect()
}

/// Internal video preprocessing entrypoint matching `docs/ipc-contract.md` Section 6.
/// Usable directly by `rust-providers` and tests.
pub async fn preprocess_video_internal(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &PreprocessVideoPayload,
) -> AppResult<VideoPreprocessResult> {
    preprocess_video_with_cancel(app, state, payload, None).await
}

/// Video preprocessing entrypoint with explicit cooperative `CancelToken` sharing
/// (recommended when called from `commands::media::preprocess_video` or `rust-providers`).
pub async fn preprocess_video_with_cancel(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &PreprocessVideoPayload,
    cancel_token: Option<CancelToken>,
) -> AppResult<VideoPreprocessResult> {
    let request_id = payload
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("media-{}", uuid::Uuid::new_v4()));

    let progress = ProgressEmitter {
        app,
        request_id: &request_id,
    };

    check_cancelled(cancel_token.as_ref())?;

    let abs_video_path = storage::resolve_media_path(state, &payload.media_path)?;
    let file_meta = std::fs::metadata(&abs_video_path).map_err(|err| {
        AppError::not_found("待预处理的视频文件不存在。").with_details(err.to_string())
    })?;
    if !file_meta.is_file() {
        return Err(AppError::validation("指定视频路径不是有效文件。"));
    }

    let settings = load_settings_or_default(state);
    validate_size_limit(MediaKind::Video, file_meta.len(), &settings)?;

    // Validate header magic + extension
    {
        let mut f = std::fs::File::open(&abs_video_path)?;
        let mut buf = [0u8; 32];
        let n = f.read(&mut buf)?;
        let ext_hint = abs_video_path.extension().and_then(|e| e.to_str());
        let fmt = detect_media_format(&buf[..n], ext_hint)?;
        if fmt.kind != MediaKind::Video {
            return Err(AppError::validation(
                "所选文件不是受支持的视频格式（MP4 / MOV / WebM）。",
            ));
        }
    }

    let normalized_media_path = storage::to_relative_path(state, &abs_video_path)
        .unwrap_or_else(|_| payload.media_path.replace('\\', "/"));

    let ffmpeg_status = resolve_ffmpeg_for_state(state, &settings);
    let (ffmpeg_path, ffprobe_path) = match (
        ffmpeg_status.available,
        ffmpeg_status.ffmpeg_path.as_deref(),
        ffmpeg_status.ffprobe_path.as_deref(),
    ) {
        (true, Some(ff), Some(fp)) => (PathBuf::from(ff), PathBuf::from(fp)),
        _ => {
            progress.emit(
                MediaProgressStage::Degraded,
                100,
                FFMPEG_INSTALL_GUIDANCE,
                None,
                None,
            );
            return Ok(VideoPreprocessResult {
                media_path: normalized_media_path,
                cover_relative_path: None,
                cover_absolute_path: None,
                keyframes: Vec::new(),
                contact_sheet_relative_path: None,
                contact_sheet_absolute_path: None,
                duration_sec: None,
                width: None,
                height: None,
                ffmpeg_used: false,
                notice: Some(FFMPEG_INSTALL_GUIDANCE.to_string()),
            });
        }
    };

    // Stage 1: Probe video metadata with ffprobe
    progress.emit(
        MediaProgressStage::Probing,
        10,
        "正在探测视频时长、分辨率与编码信息...",
        None,
        None,
    );
    check_cancelled(cancel_token.as_ref())?;

    let probe_meta =
        probe_video_metadata_async(&ffprobe_path, &abs_video_path, cancel_token.as_ref()).await?;
    validate_video_duration_limit(probe_meta.duration_sec, &settings)?;

    let cache_dir = storage::create_cache_subdir(state, "kf")?;
    let extract_ctx = FrameExtractContext {
        ffmpeg_path: &ffmpeg_path,
        video_path: &abs_video_path,
        cache_dir: &cache_dir,
        cancel_token: cancel_token.as_ref(),
    };

    // Stage 2: Extract cover frame
    progress.emit(
        MediaProgressStage::ExtractingCover,
        22,
        "正在提取视频封面帧...",
        None,
        None,
    );
    check_cancelled(cancel_token.as_ref())?;

    let cover_ts = match probe_meta.duration_sec {
        Some(d) if d.is_finite() && d > 1.0 => (d * 0.1).min(1.5),
        _ => 0.0,
    };
    let cover_abs = extract_single_frame_with_fallback(&extract_ctx, cover_ts, "cover", 1280).await?;
    let (cover_rel, cover_abs_str) = match cover_abs {
        Some(path) => (
            Some(storage::to_relative_path(state, &path)?),
            Some(path.to_string_lossy().to_string()),
        ),
        None => (None, None),
    };

    // Stage 3: Scene change detection + adaptive 4–9 keyframe extraction
    let target_keyframes = payload
        .max_keyframes
        .unwrap_or(settings.video_keyframe_count)
        .clamp(MIN_KEYFRAMES as u32, MAX_KEYFRAMES as u32) as usize;

    progress.emit(
        MediaProgressStage::ExtractingKeyframes,
        32,
        "正在执行场景切换检测以定位关键画面...",
        Some(0),
        Some(target_keyframes as u32),
    );
    check_cancelled(cancel_token.as_ref())?;

    let scene_timestamps =
        detect_scene_timestamps(&ffmpeg_path, &abs_video_path, cancel_token.as_ref()).await?;
    let selected_timestamps =
        select_keyframe_timestamps(&scene_timestamps, probe_meta.duration_sec, target_keyframes);

    let total_frames = selected_timestamps.len() as u32;
    let mut keyframes: Vec<VideoKeyframeItem> = Vec::with_capacity(selected_timestamps.len());
    let mut sheet_inputs: Vec<ContactSheetFrame> = Vec::with_capacity(selected_timestamps.len());

    for (idx, ts) in selected_timestamps.iter().copied().enumerate() {
        check_cancelled(cancel_token.as_ref())?;

        let frame_num = (idx as u32) + 1;
        let progress_pct = 42u8
            .saturating_add(((idx as u32 * 40) / total_frames.max(1)) as u8)
            .min(82);
        progress.emit(
            MediaProgressStage::ExtractingKeyframes,
            progress_pct,
            format!("正在抽取第 {frame_num} / {total_frames} 帧关键帧..."),
            Some(frame_num),
            Some(total_frames),
        );

        let stem = format!("frame_{frame_num:02}");
        if let Some(frame_path) =
            extract_single_frame_with_fallback(&extract_ctx, ts, &stem, 960).await?
        {
            let rel_path = storage::to_relative_path(state, &frame_path)?;
            let abs_str = frame_path.to_string_lossy().to_string();
            let display_index = (keyframes.len() as u32) + 1;
            keyframes.push(VideoKeyframeItem {
                index: display_index,
                timestamp_sec: ts,
                relative_path: rel_path,
                absolute_path: abs_str,
            });
            sheet_inputs.push(ContactSheetFrame {
                index: display_index,
                timestamp_sec: ts,
                image_path: frame_path,
            });
        }
    }

    if keyframes.is_empty() {
        return Err(AppError::media_failed(
            "未能从视频中抽取到任何有效关键帧，请确认视频流未损坏或转换编码后重试。",
        ));
    }

    // Stage 4: Pure-Rust Contact Sheet PNG generation
    let generate_sheet = payload.generate_contact_sheet.unwrap_or(true);
    let (contact_sheet_rel, contact_sheet_abs) = if generate_sheet {
        check_cancelled(cancel_token.as_ref())?;
        progress.emit(
            MediaProgressStage::StitchingContactSheet,
            88,
            format!(
                "正在使用纯 Rust 渲染 {} 帧带时间戳的关键帧拼图...",
                sheet_inputs.len()
            ),
            Some(keyframes.len() as u32),
            Some(keyframes.len() as u32),
        );

        let sheet_path = cache_dir.join("contact_sheet.png");
        let sheet_path_for_task = sheet_path.clone();
        tokio::task::spawn_blocking(move || render_contact_sheet(&sheet_inputs, &sheet_path_for_task))
            .await
            .map_err(|err| {
                AppError::media_failed("关键帧拼图渲染任务异常中断。")
                    .with_details(err.to_string())
            })??;

        let rel = storage::to_relative_path(state, &sheet_path)?;
        (Some(rel), Some(sheet_path.to_string_lossy().to_string()))
    } else {
        (None, None)
    };

    // Stage 5: Completed
    progress.emit(
        MediaProgressStage::Completed,
        100,
        format!("视频预处理完成，共提取 {} 张关键帧。", keyframes.len()),
        Some(keyframes.len() as u32),
        Some(keyframes.len() as u32),
    );

    Ok(VideoPreprocessResult {
        media_path: normalized_media_path,
        cover_relative_path: cover_rel,
        cover_absolute_path: cover_abs_str,
        keyframes,
        contact_sheet_relative_path: contact_sheet_rel,
        contact_sheet_absolute_path: contact_sheet_abs,
        duration_sec: probe_meta.duration_sec,
        width: probe_meta.width,
        height: probe_meta.height,
        ffmpeg_used: true,
        notice: None,
    })
}

async fn detect_scene_timestamps(
    ffmpeg_path: &Path,
    video_path: &Path,
    cancel_token: Option<&CancelToken>,
) -> AppResult<Vec<f64>> {
    let args: Vec<&OsStr> = vec![
        OsStr::new("-hide_banner"),
        OsStr::new("-nostats"),
        OsStr::new("-i"),
        video_path.as_os_str(),
        OsStr::new("-vf"),
        OsStr::new(SCENE_DETECT_FILTER),
        OsStr::new("-an"),
        OsStr::new("-sn"),
        OsStr::new("-dn"),
        OsStr::new("-f"),
        OsStr::new("null"),
        OsStr::new("-"),
    ];

    match run_command_cancellable(ffmpeg_path, args, Duration::from_secs(90), cancel_token).await {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let pts = parse_showinfo_pts_times(&stderr);
            if !output.status.success() && pts.is_empty() {
                tracing::warn!(
                    "Scene detection exited non-zero; falling back to uniform keyframe sampling: {}",
                    sanitize_sensitive_text(&stderr)
                );
            }
            Ok(pts)
        }
        Err(err) if err.code == crate::error::ErrorCode::Cancelled => Err(err),
        Err(err) => {
            tracing::warn!(
                "Scene detection failed; falling back to uniform keyframe sampling: {}",
                sanitize_sensitive_text(&err.to_string())
            );
            Ok(Vec::new())
        }
    }
}

async fn extract_single_frame_with_fallback(
    ctx: &FrameExtractContext<'_>,
    timestamp_sec: f64,
    stem: &str,
    max_width: u32,
) -> AppResult<Option<PathBuf>> {
    let primary_path = ctx.cache_dir.join(format!("{stem}.jpg"));
    if run_extract_frame(ctx, timestamp_sec, &primary_path, max_width).await? {
        return Ok(Some(primary_path));
    }

    // Retry slightly earlier if seeking right near EOF produced an empty output
    if timestamp_sec > 0.05 {
        let retry_ts = (timestamp_sec - 0.5).max(0.0);
        let fallback_path = ctx.cache_dir.join(format!("{stem}_fallback.jpg"));
        if run_extract_frame(ctx, retry_ts, &fallback_path, max_width).await? {
            return Ok(Some(fallback_path));
        }
    }

    Ok(None)
}

async fn run_extract_frame(
    ctx: &FrameExtractContext<'_>,
    timestamp_sec: f64,
    output_path: &Path,
    max_width: u32,
) -> AppResult<bool> {
    let ts_str = format!("{:.3}", timestamp_sec.max(0.0));
    let scale_filter = format!("scale='min({max_width},iw)':-2");
    let args: Vec<&OsStr> = vec![
        OsStr::new("-hide_banner"),
        OsStr::new("-loglevel"),
        OsStr::new("error"),
        OsStr::new("-n"),
        OsStr::new("-ss"),
        OsStr::new(&ts_str),
        OsStr::new("-i"),
        ctx.video_path.as_os_str(),
        OsStr::new("-frames:v"),
        OsStr::new("1"),
        OsStr::new("-vf"),
        OsStr::new(&scale_filter),
        OsStr::new("-q:v"),
        OsStr::new("2"),
        output_path.as_os_str(),
    ];

    let output = run_command_cancellable(
        ctx.ffmpeg_path,
        args,
        Duration::from_secs(25),
        ctx.cancel_token,
    )
    .await?;
    if !output.status.success() {
        return Ok(false);
    }

    let ok = std::fs::metadata(output_path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_showinfo_pts_timestamps() {
        let stderr = r#"
[Parsed_showinfo_1 @ 0x1] n:   0 pts:  12000 pts_time:1.250   pos:  1024
[Parsed_showinfo_1 @ 0x1] n:   1 pts:  48000 pts_time:5.5     pos:  4096
[Parsed_showinfo_1 @ 0x1] n:   2 pts:  96000 pts_time:11.025  pos:  8192
"#;
        let pts = parse_showinfo_pts_times(stderr);
        assert_eq!(pts, vec![1.25, 5.5, 11.025]);
    }

    #[test]
    fn backfills_static_video_to_target_count() {
        let selected = select_keyframe_timestamps(&[], Some(30.0), 6);
        assert_eq!(selected.len(), 6);
        assert!(selected.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn keeps_scene_cuts_when_within_4_to_target() {
        let scenes = vec![2.0, 8.5, 15.0, 22.0, 27.5];
        let selected = select_keyframe_timestamps(&scenes, Some(30.0), 6);
        assert_eq!(selected, scenes);
    }

    #[test]
    fn downsamples_fast_cuts_to_max_9() {
        let scenes: Vec<f64> = (1..=20).map(|i| f64::from(i) * 1.4).collect();
        let selected = select_keyframe_timestamps(&scenes, Some(30.0), 12);
        assert_eq!(selected.len(), 9);
        assert!(selected.windows(2).all(|w| w[0] < w[1]));
    }
}
