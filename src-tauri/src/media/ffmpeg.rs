//! Safe FFmpeg / FFprobe binary discovery, version parsing, subprocess helpers
//! (strictly no `cmd /C`, Windows `CREATE_NO_WINDOW`), and `ffprobe` metadata extraction.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::models::{FfmpegSource, FfmpegStatus};
use crate::state::CancelToken;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const FFMPEG_BIN: &str = "ffmpeg.exe";
#[cfg(not(windows))]
const FFMPEG_BIN: &str = "ffmpeg";

#[cfg(windows)]
const FFPROBE_BIN: &str = "ffprobe.exe";
#[cfg(not(windows))]
const FFPROBE_BIN: &str = "ffprobe";

/// Clear Chinese guidance shown whenever FFmpeg/FFprobe is unavailable.
pub const FFMPEG_INSTALL_GUIDANCE: &str = "未检测到可用的 FFmpeg / FFprobe，视频元信息解析与关键帧抽帧已自动降级（图片反推功能不受任何影响）。请在 Windows 终端运行 `winget install Gyan.FFmpeg` 安装后重启应用，或在「设置」中手动指定 ffmpeg.exe 所在路径。";

/// Parsed video metadata returned by `ffprobe`.
#[derive(Debug, Clone, Default)]
pub struct VideoProbeMetadata {
    pub duration_sec: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub codec_name: Option<String>,
    pub has_audio: bool,
}

#[derive(Debug, Clone)]
struct CachedProbeEntry {
    custom_path: Option<String>,
    status: FfmpegStatus,
}

static PROBE_CACHE: OnceLock<RwLock<Option<CachedProbeEntry>>> = OnceLock::new();

fn probe_cache() -> &'static RwLock<Option<CachedProbeEntry>> {
    PROBE_CACHE.get_or_init(|| RwLock::new(None))
}

/// Builds a synchronous `std::process::Command` with `CREATE_NO_WINDOW` on Windows.
/// Never invokes `cmd /C` or shell string interpolation.
pub fn build_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Builds an async `tokio::process::Command` with `CREATE_NO_WINDOW` on Windows.
/// Never invokes `cmd /C` or shell string interpolation.
pub fn build_tokio_command<S: AsRef<OsStr>>(program: S) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Runs an external program asynchronously with timeout and cooperative `CancelToken` support.
/// Kills the child process if cancelled or timed out so no orphan `ffmpeg.exe` processes remain.
pub async fn run_command_cancellable<S, I, A>(
    program: S,
    args: I,
    timeout: Duration,
    cancel_token: Option<&CancelToken>,
) -> AppResult<Output>
where
    S: AsRef<OsStr>,
    I: IntoIterator<Item = A>,
    A: AsRef<OsStr>,
{
    if cancel_token.is_some_and(CancelToken::is_cancelled) {
        return Err(AppError::cancelled());
    }

    let mut cmd = build_tokio_command(program);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|err| {
        AppError::media_failed("启动 FFmpeg/FFprobe 进程失败。").with_details(err.to_string())
    })?;

    let stdout_handle = child.stdout.take();
    let stderr_handle = child.stderr.take();

    let stdout_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut out) = stdout_handle {
            let _ = tokio::io::AsyncReadExt::read_to_end(&mut out, &mut buf).await;
        }
        buf
    });

    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut err) = stderr_handle {
            let _ = tokio::io::AsyncReadExt::read_to_end(&mut err, &mut buf).await;
        }
        buf
    });

    let status_res = if let Some(token) = cancel_token {
        tokio::select! {
            _ = token.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                stdout_task.abort();
                stderr_task.abort();
                return Err(AppError::cancelled());
            }
            timed = tokio::time::timeout(timeout, child.wait()) => {
                match timed {
                    Ok(Ok(status)) => Ok(status),
                    Ok(Err(err)) => Err(AppError::media_failed("等待媒体处理子进程结束失败。").with_details(err.to_string())),
                    Err(_) => {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        stdout_task.abort();
                        stderr_task.abort();
                        Err(AppError::media_failed("媒体处理超时，请检查视频编码或尝试更短视频。"))
                    }
                }
            }
        }
    } else {
        match tokio::time::timeout(timeout, child.wait()).await {
            Ok(Ok(status)) => Ok(status),
            Ok(Err(err)) => {
                Err(AppError::media_failed("等待媒体处理子进程结束失败。")
                    .with_details(err.to_string()))
            }
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                stdout_task.abort();
                stderr_task.abort();
                Err(AppError::media_failed(
                    "媒体处理超时，请检查视频编码或尝试更短视频。",
                ))
            }
        }
    };

    let status = status_res?;
    let stdout = stdout_task.await.unwrap_or_default();
    let stderr = stderr_task.await.unwrap_or_default();

    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Probes local `ffmpeg` and `ffprobe` binaries without ever panicking.
/// Order: custom path > process `PATH` > Windows Registry User/Machine PATH > WinGet/Scoop/fallback.
pub fn probe_ffmpeg_status(custom_path: Option<&str>, force_refresh: bool) -> FfmpegStatus {
    let normalized_custom = custom_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    if !force_refresh {
        if let Ok(guard) = probe_cache().read() {
            if let Some(entry) = guard.as_ref() {
                if entry.custom_path == normalized_custom {
                    return entry.status.clone();
                }
            }
        }
    }

    let status = discover_ffmpeg(normalized_custom.as_deref());

    if let Ok(mut guard) = probe_cache().write() {
        *guard = Some(CachedProbeEntry {
            custom_path: normalized_custom,
            status: status.clone(),
        });
    }

    status
}

fn discover_ffmpeg(custom_path: Option<&str>) -> FfmpegStatus {
    // 1. User-configured custom path (either directory or direct binary path)
    if let Some(custom) = custom_path {
        if let Some(found) = try_custom_path(Path::new(custom)) {
            return found;
        }
    }

    // 2. Process PATH environment variable
    if let Some(path_os) = std::env::var_os("PATH") {
        let dirs: Vec<PathBuf> = std::env::split_paths(&path_os).collect();
        if let Some(found) = search_directories(&dirs, FfmpegSource::SystemPath) {
            return found;
        }
    }

    // Fallback direct invocation by binary name in case OS resolves it outside split PATH
    if let Some(status) = try_binary_pair(
        Path::new(FFMPEG_BIN),
        Some(Path::new(FFPROBE_BIN)),
        FfmpegSource::SystemPath,
    ) {
        return status;
    }

    // 3. Windows Registry User / Machine PATH
    #[cfg(windows)]
    {
        let registry_dirs = read_windows_registry_path_dirs();
        if let Some(found) = search_directories(&registry_dirs, FfmpegSource::WindowsRegistry) {
            return found;
        }
    }

    // 4. WinGet default package directories and common Windows fallback locations
    #[cfg(windows)]
    {
        let fallback_bins = collect_windows_winget_and_fallback_bins();
        for ffmpeg_bin in fallback_bins {
            let ffprobe_bin = sibling_ffprobe(&ffmpeg_bin);
            if let Some(status) = try_binary_pair(
                &ffmpeg_bin,
                ffprobe_bin.as_deref(),
                FfmpegSource::WingetOrFallback,
            ) {
                return status;
            }
        }
    }

    // 5. Unavailable — never panic
    FfmpegStatus {
        available: false,
        version: None,
        ffmpeg_path: None,
        ffprobe_path: None,
        source: FfmpegSource::Unavailable,
    }
}

fn try_custom_path(custom: &Path) -> Option<FfmpegStatus> {
    if custom.is_dir() {
        let ffmpeg_bin = custom.join(FFMPEG_BIN);
        if ffmpeg_bin.is_file() {
            let ffprobe_bin = sibling_ffprobe(&ffmpeg_bin);
            return try_binary_pair(&ffmpeg_bin, ffprobe_bin.as_deref(), FfmpegSource::Custom);
        }
        let nested_bin = custom.join("bin").join(FFMPEG_BIN);
        if nested_bin.is_file() {
            let ffprobe_bin = sibling_ffprobe(&nested_bin);
            return try_binary_pair(&nested_bin, ffprobe_bin.as_deref(), FfmpegSource::Custom);
        }
        return None;
    }

    if custom.is_file() {
        let ffprobe_bin = sibling_ffprobe(custom);
        return try_binary_pair(custom, ffprobe_bin.as_deref(), FfmpegSource::Custom);
    }

    None
}

fn search_directories(dirs: &[PathBuf], source: FfmpegSource) -> Option<FfmpegStatus> {
    for dir in dirs {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(FFMPEG_BIN);
        if !candidate.is_file() {
            continue;
        }
        let ffprobe = sibling_ffprobe(&candidate).or_else(|| find_binary_in_dirs(dirs, FFPROBE_BIN));
        if let Some(status) = try_binary_pair(&candidate, ffprobe.as_deref(), source) {
            return Some(status);
        }
    }
    None
}

fn find_binary_in_dirs(dirs: &[PathBuf], bin_name: &str) -> Option<PathBuf> {
    for dir in dirs {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn sibling_ffprobe(ffmpeg_path: &Path) -> Option<PathBuf> {
    let parent = ffmpeg_path.parent()?;
    let direct = parent.join(FFPROBE_BIN);
    if direct.is_file() {
        return Some(direct);
    }
    #[cfg(windows)]
    {
        let no_ext = parent.join("ffprobe");
        if no_ext.is_file() {
            return Some(no_ext);
        }
    }
    None
}

fn try_binary_pair(
    ffmpeg_path: &Path,
    ffprobe_candidate: Option<&Path>,
    source: FfmpegSource,
) -> Option<FfmpegStatus> {
    let version = probe_ffmpeg_version(ffmpeg_path)?;

    let verified_ffprobe = ffprobe_candidate
        .filter(|probe| verify_ffprobe(probe))
        .map(|p| p.to_string_lossy().to_string());

    Some(FfmpegStatus {
        available: true,
        version: Some(version),
        ffmpeg_path: Some(ffmpeg_path.to_string_lossy().to_string()),
        ffprobe_path: verified_ffprobe,
        source,
    })
}

fn probe_ffmpeg_version(ffmpeg_path: &Path) -> Option<String> {
    let output = build_command(ffmpeg_path)
        .arg("-version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ffmpeg_version_output(&stdout)
}

fn verify_ffprobe(ffprobe_path: &Path) -> bool {
    build_command(ffprobe_path)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Extracts the clean FFmpeg version token from `ffmpeg -version` stdout.
pub fn parse_ffmpeg_version_output(stdout: &str) -> Option<String> {
    let first_line = stdout.lines().next()?.trim();
    let lower = first_line.to_ascii_lowercase();
    let idx = lower.find("ffmpeg version ")?;
    let rest = first_line[idx + "ffmpeg version ".len()..].trim();
    let token = rest.split_whitespace().next()?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

#[cfg(windows)]
fn read_windows_registry_path_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let queries = [
        (r"HKCU\Environment", "Path"),
        (
            r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            "Path",
        ),
    ];

    for (key, value_name) in queries {
        let Ok(output) = build_command("reg")
            .args(["query", key, "/v", value_name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for raw_path in parse_reg_query_path_entries(&text) {
            let expanded = expand_windows_env_vars(&raw_path);
            let path = PathBuf::from(expanded.trim());
            if !path.as_os_str().is_empty() && !dirs.contains(&path) {
                dirs.push(path);
            }
        }
    }

    dirs
}

/// Parses `;`-delimited PATH entries from `reg query ... /v Path` output.
pub fn parse_reg_query_path_entries(reg_stdout: &str) -> Vec<String> {
    let mut entries = Vec::new();
    for line in reg_stdout.lines() {
        let trimmed = line.trim();
        let value_part = trimmed
            .split_once("REG_EXPAND_SZ")
            .or_else(|| trimmed.split_once("REG_SZ"))
            .map(|(_, rhs)| rhs.trim());
        if let Some(path_str) = value_part {
            for segment in path_str.split(';') {
                let cleaned = segment.trim().trim_matches('"');
                if !cleaned.is_empty() {
                    entries.push(cleaned.to_string());
                }
            }
        }
    }
    entries
}

#[cfg(windows)]
fn expand_windows_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let mut var_name = String::new();
            let mut closed = false;
            for next_ch in chars.by_ref() {
                if next_ch == '%' {
                    closed = true;
                    break;
                }
                var_name.push(next_ch);
            }
            if closed && !var_name.is_empty() {
                if let Ok(val) = std::env::var(&var_name) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(&var_name);
                    out.push('%');
                }
            } else {
                out.push('%');
                out.push_str(&var_name);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(windows)]
fn collect_windows_winget_and_fallback_bins() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let local_base = PathBuf::from(local_app_data);

        // WinGet shim link
        let winget_link = local_base
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join(FFMPEG_BIN);
        if winget_link.is_file() {
            candidates.push(winget_link);
        }

        // WinGet Packages directory (e.g. Gyan.FFmpeg_Microsoft.Winget.Source_...)
        let winget_pkgs = local_base.join("Microsoft").join("WinGet").join("Packages");
        if let Ok(read_dir) = std::fs::read_dir(&winget_pkgs) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.contains("ffmpeg") {
                    collect_binary_bounded(&entry.path(), FFMPEG_BIN, 5, &mut candidates);
                }
            }
        }
    }

    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let profile = PathBuf::from(user_profile);
        for rel in [
            r"scoop\shims\ffmpeg.exe",
            r"scoop\apps\ffmpeg\current\bin\ffmpeg.exe",
        ] {
            let p = profile.join(rel);
            if p.is_file() {
                candidates.push(p);
            }
        }
    }

    let static_fallbacks = [
        PathBuf::from(r"C:\ProgramData\chocolatey\bin\ffmpeg.exe"),
        PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe"),
        PathBuf::from(r"C:\Program Files\ffmpeg\bin\ffmpeg.exe"),
    ];
    for path in static_fallbacks {
        if path.is_file() {
            candidates.push(path);
        }
    }

    candidates
}

#[cfg(windows)]
fn collect_binary_bounded(dir: &Path, target_name: &str, max_depth: usize, out: &mut Vec<PathBuf>) {
    if max_depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(target_name)
            {
                out.push(path);
            }
        } else if path.is_dir() {
            collect_binary_bounded(&path, target_name, max_depth - 1, out);
        }
    }
}

// --- FFprobe JSON Metadata Extraction ---

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    format: Option<FfprobeFormat>,
    streams: Option<Vec<FfprobeStream>>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<String>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    tags: Option<FfprobeStreamTags>,
    side_data_list: Option<Vec<FfprobeSideData>>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStreamTags {
    rotate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeSideData {
    rotation: Option<i32>,
}

/// Synchronously runs `ffprobe -v quiet -print_format json -show_format -show_streams <video>`.
pub fn probe_video_metadata(
    ffprobe_path: &Path,
    video_path: &Path,
) -> AppResult<VideoProbeMetadata> {
    let output = build_command(ffprobe_path)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(video_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| {
            AppError::media_failed("调用 ffprobe 解析视频信息失败。").with_details(err.to_string())
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(
            AppError::media_failed("视频文件无法被 ffprobe 解析，请确认素材完整且编码受支持。")
                .with_details(stderr.to_string()),
        );
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ffprobe_json(&stdout)
}

/// Async cancellable version of `probe_video_metadata`.
pub async fn probe_video_metadata_async(
    ffprobe_path: &Path,
    video_path: &Path,
    cancel_token: Option<&CancelToken>,
) -> AppResult<VideoProbeMetadata> {
    let args: Vec<&OsStr> = vec![
        OsStr::new("-v"),
        OsStr::new("quiet"),
        OsStr::new("-print_format"),
        OsStr::new("json"),
        OsStr::new("-show_format"),
        OsStr::new("-show_streams"),
        video_path.as_os_str(),
    ];
    let output =
        run_command_cancellable(ffprobe_path, args, Duration::from_secs(30), cancel_token).await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(
            AppError::media_failed("视频文件无法被 ffprobe 解析，请确认素材完整且编码受支持。")
                .with_details(stderr.to_string()),
        );
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ffprobe_json(&stdout)
}

/// Parses `ffprobe -print_format json -show_format -show_streams` output into `VideoProbeMetadata`.
pub fn parse_ffprobe_json(json_str: &str) -> AppResult<VideoProbeMetadata> {
    let parsed: FfprobeOutput = serde_json::from_str(json_str).map_err(|err| {
        AppError::media_failed("解析 ffprobe 返回的 JSON 元信息失败。")
            .with_details(err.to_string())
    })?;

    let mut meta = VideoProbeMetadata {
        duration_sec: parsed
            .format
            .as_ref()
            .and_then(|format| format.duration.as_deref())
            .and_then(parse_positive_f64),
        ..Default::default()
    };

    if let Some(streams) = parsed.streams {
        for stream in streams {
            match stream.codec_type.as_deref() {
                Some("video") if meta.width.is_none() => {
                    let rotated = is_quarter_turn_rotated(&stream);
                    if rotated {
                        meta.width = stream.height;
                        meta.height = stream.width;
                    } else {
                        meta.width = stream.width;
                        meta.height = stream.height;
                    }
                    meta.codec_name = stream.codec_name;
                    meta.fps = stream
                        .avg_frame_rate
                        .as_deref()
                        .and_then(parse_ffprobe_rate)
                        .or_else(|| stream.r_frame_rate.as_deref().and_then(parse_ffprobe_rate));
                    if meta.duration_sec.is_none() {
                        meta.duration_sec =
                            stream.duration.as_deref().and_then(parse_positive_f64);
                    }
                }
                Some("audio") => {
                    meta.has_audio = true;
                }
                _ => {}
            }
        }
    }

    Ok(meta)
}

fn is_quarter_turn_rotated(stream: &FfprobeStream) -> bool {
    let tag_rotated = stream
        .tags
        .as_ref()
        .and_then(|tags| tags.rotate.as_deref())
        .and_then(|rot_str| rot_str.trim().parse::<i32>().ok())
        .is_some_and(|deg| matches!(deg.rem_euclid(360), 90 | 270));

    if tag_rotated {
        return true;
    }

    stream.side_data_list.as_ref().is_some_and(|side_data| {
        side_data.iter().any(|item| {
            item.rotation
                .is_some_and(|deg| matches!(deg.rem_euclid(360), 90 | 270))
        })
    })
}

fn parse_positive_f64(raw: &str) -> Option<f64> {
    let val = raw.trim().parse::<f64>().ok()?;
    if val.is_finite() && val > 0.0 {
        Some(val)
    } else {
        None
    }
}

fn parse_ffprobe_rate(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if let Some((num_s, den_s)) = trimmed.split_once('/') {
        let num = num_s.trim().parse::<f64>().ok()?;
        let den = den_s.trim().parse::<f64>().ok()?;
        if num.is_finite() && den.is_finite() && num > 0.0 && den > 0.0 {
            let fps = num / den;
            if fps.is_finite() && fps > 0.0 {
                return Some((fps * 100.0).round() / 100.0);
            }
        }
        None
    } else {
        parse_positive_f64(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ffmpeg_version_line() {
        let sample = "ffmpeg version 7.1-essentials_build-www.gyan.dev Copyright (c) 2000-2024";
        assert_eq!(
            parse_ffmpeg_version_output(sample).as_deref(),
            Some("7.1-essentials_build-www.gyan.dev")
        );
    }

    #[test]
    fn parses_ffprobe_json_with_rotation() {
        let json = r#"{
            "format": { "duration": "12.450000" },
            "streams": [
                {
                    "codec_type": "video",
                    "codec_name": "h264",
                    "width": 1920,
                    "height": 1080,
                    "avg_frame_rate": "30000/1001",
                    "side_data_list": [{ "rotation": -90 }]
                },
                {
                    "codec_type": "audio",
                    "codec_name": "aac"
                }
            ]
        }"#;
        let meta = parse_ffprobe_json(json).expect("parse json");
        assert_eq!(meta.width, Some(1080));
        assert_eq!(meta.height, Some(1920));
        assert_eq!(meta.codec_name.as_deref(), Some("h264"));
        assert_eq!(meta.fps, Some(29.97));
        assert!(meta.has_audio);
        assert!((meta.duration_sec.unwrap_or(0.0) - 12.45).abs() < 0.001);
    }

    #[test]
    fn parses_reg_query_path_entries() {
        let stdout = r#"
HKEY_CURRENT_USER\Environment
    Path    REG_EXPAND_SZ    C:\Tools\ffmpeg\bin;%USERPROFILE%\scoop\shims;
"#;
        let entries = parse_reg_query_path_entries(stdout);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], r"C:\Tools\ffmpeg\bin");
        assert_eq!(entries[1], r"%USERPROFILE%\scoop\shims");
    }
}
