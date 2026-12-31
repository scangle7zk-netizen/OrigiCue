//! Local media/cache path resolution, path-traversal guards, non-overwriting file writes,
//! and project export helpers.
//! Owned by `rust-core`.

pub mod export;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use chrono::Utc;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::DataDirSubpath;
use crate::state::AppState;

pub use export::{
    export_board_package, export_knowledge_package, export_project_package, render_board_markdown,
    render_knowledge_markdown, render_project_markdown, save_board_map_png_file,
    ExportPromptBundle,
};

const MAX_UUID_WRITE_ATTEMPTS: usize = 5;

/// Removes the Windows verbatim `\\?\` prefix returned by `std::fs::canonicalize`
/// so paths remain compatible with Tauri `convertFileSrc` and `explorer.exe`.
pub fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(stripped);
    }
    path
}

/// Normalizes and validates a file extension (1..=10 ASCII alphanumeric characters).
pub fn normalize_extension(ext: &str) -> AppResult<String> {
    let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if cleaned.is_empty()
        || cleaned.len() > 10
        || !cleaned.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(AppError::validation("文件扩展名非法，仅允许字母与数字。"));
    }
    Ok(cleaned)
}

fn ensure_dir_exists(dir: &Path) -> AppResult<PathBuf> {
    if !dir.exists() {
        fs::create_dir_all(dir)?;
    }
    fs::canonicalize(dir).map_err(|err| {
        AppError::storage("无法解析本地数据目录路径，请检查目录权限。").with_details(err.to_string())
    })
}

/// Rejects any symlink along the relative segments under `canonical_root`,
/// and guarantees that the deepest existing ancestor (or full target) stays within `canonical_root`.
fn verify_no_escape(canonical_root: &Path, segments: &[&str]) -> AppResult<PathBuf> {
    let mut current = canonical_root.to_path_buf();
    let mut deepest_existing = canonical_root.to_path_buf();
    let mut remaining_start_idx: Option<usize> = None;

    for (idx, segment) in segments.iter().enumerate() {
        current.push(segment);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(AppError::storage("检测到非法符号链接路径，已拒绝访问。"));
                }
                deepest_existing = current.clone();
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                remaining_start_idx = Some(idx);
                break;
            }
            Err(err) => {
                return Err(AppError::storage("校验本地路径权限失败。").with_details(err.to_string()));
            }
        }
    }

    let canonical_deepest = fs::canonicalize(&deepest_existing).map_err(|err| {
        AppError::storage("无法规范化目标本地路径。").with_details(err.to_string())
    })?;

    if !canonical_deepest.starts_with(canonical_root) {
        return Err(AppError::storage("检测到越界路径访问，已拦截。"));
    }

    let mut verified = strip_windows_verbatim_prefix(canonical_deepest);
    if let Some(start_idx) = remaining_start_idx {
        for segment in &segments[start_idx..] {
            verified.push(segment);
        }
    }
    Ok(verified)
}

fn parse_safe_relative_segments(relative_path: &str) -> AppResult<Vec<String>> {
    let trimmed = relative_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::storage("媒体相对路径不能为空。"));
    }
    if trimmed.contains('\0') {
        return Err(AppError::storage("路径包含非法空字符，已拒绝访问。"));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(AppError::storage("不允许使用绝对路径或根目录路径。"));
    }

    let normalized = trimmed.replace('\\', "/");
    let mut segments = Vec::new();

    for raw_seg in normalized.split('/') {
        if raw_seg.is_empty() || raw_seg == "." {
            return Err(AppError::storage("路径包含非法空段或相对目录符，已拒绝访问。"));
        }
        if raw_seg == ".."
            || raw_seg.contains(':')
            || raw_seg.chars().any(char::is_control)
        {
            return Err(AppError::storage("检测到非法路径穿越或盘符越界，已拒绝访问。"));
        }
        segments.push(raw_seg.to_string());
    }

    // Double-check using std::path::Path components as well
    let path_check = Path::new(&normalized);
    for comp in path_check.components() {
        match comp {
            Component::Normal(_) => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) | Component::CurDir => {
                return Err(AppError::storage("检测到非法路径组件，已拒绝访问。"));
            }
        }
    }

    Ok(segments)
}

/// Resolves a portable relative path (`media/...` or `cache/...`) to a safe absolute path,
/// strictly rejecting `..`, drive-letter escapes, and symlink escapes outside
/// `AppState::media_dir` or `AppState::cache_dir`.
pub fn resolve_media_path(state: &AppState, relative_path: &str) -> AppResult<PathBuf> {
    let segments = parse_safe_relative_segments(relative_path)?;
    if segments.len() < 2 {
        return Err(AppError::storage(
            "媒体路径格式无效，必须位于 media/ 或 cache/ 子目录内。",
        ));
    }

    let root_dir = match segments[0].as_str() {
        "media" => &state.media_dir,
        "cache" => &state.cache_dir,
        _ => {
            return Err(AppError::storage(
                "仅允许访问应用本地 media/ 或 cache/ 目录内的文件。",
            ));
        }
    };

    let canonical_root = ensure_dir_exists(root_dir)?;
    let tail_refs: Vec<&str> = segments[1..].iter().map(String::as_str).collect();
    verify_no_escape(&canonical_root, &tail_refs)
}

/// Resolves an optional relative path (`media/...` or `cache/...`) to a UTF-8 absolute path string.
/// Returns `None` if input is `None`, empty, or fails validation.
pub fn resolve_optional_media_abs_string(
    state: &AppState,
    relative_path: Option<&str>,
) -> Option<String> {
    let rel = relative_path?.trim();
    if rel.is_empty() {
        return None;
    }
    resolve_media_path(state, rel)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Resolves an allowlisted subdirectory of `AppState::data_dir` (`media`, `logs`, `cache`, or root).
pub fn resolve_data_subdir(state: &AppState, subpath: Option<DataDirSubpath>) -> AppResult<PathBuf> {
    let canonical_data = ensure_dir_exists(&state.data_dir)?;
    let subdir_name = match subpath {
        None => return Ok(strip_windows_verbatim_prefix(canonical_data)),
        Some(DataDirSubpath::Media) => "media",
        Some(DataDirSubpath::Logs) => "logs",
        Some(DataDirSubpath::Cache) => "cache",
    };

    let target = state.data_dir.join(subdir_name);
    if !target.exists() {
        fs::create_dir_all(&target)?;
    }
    verify_no_escape(&canonical_data, &[subdir_name])
}

/// Verifies that `candidate` resolves strictly inside `AppState::data_dir` without symlink escape.
pub fn resolve_allowed_local_path(state: &AppState, candidate: &Path) -> AppResult<PathBuf> {
    let canonical_data = ensure_dir_exists(&state.data_dir)?;

    let canonical_candidate = fs::canonicalize(candidate).map_err(|err| {
        AppError::storage("目标本地文件不存在或无法访问。").with_details(err.to_string())
    })?;

    if !canonical_candidate.starts_with(&canonical_data) {
        return Err(AppError::storage("目标路径超出应用数据目录边界，已拒绝操作。"));
    }

    let rel = canonical_candidate
        .strip_prefix(&canonical_data)
        .map_err(|_| AppError::storage("目标路径超出应用数据目录边界，已拒绝操作。"))?;

    let mut rel_segments = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(os_str) => {
                let s = os_str
                    .to_str()
                    .ok_or_else(|| AppError::storage("路径包含非法非 UTF-8 字符。"))?;
                rel_segments.push(s);
            }
            _ => return Err(AppError::storage("路径包含非法组件，已拒绝操作。")),
        }
    }

    verify_no_escape(&canonical_data, &rel_segments)
}

/// Converts an absolute path inside `media_dir` or `cache_dir` into a forward-slash relative path
/// (`media/...` or `cache/...`).
pub fn to_relative_path(state: &AppState, absolute_path: &Path) -> AppResult<String> {
    if absolute_path.as_os_str().is_empty() {
        return Err(AppError::storage("目标绝对路径不能为空。"));
    }

    let canonical_media = ensure_dir_exists(&state.media_dir)?;
    let canonical_cache = ensure_dir_exists(&state.cache_dir)?;

    let canonical_target = if absolute_path.exists() {
        fs::canonicalize(absolute_path).map_err(|err| {
            AppError::storage("无法规范化目标路径。").with_details(err.to_string())
        })?
    } else {
        // Handle not-yet-created file by canonicalizing its existing parent directory
        let parent = absolute_path
            .parent()
            .ok_or_else(|| AppError::storage("目标路径缺少父目录。"))?;
        let file_name = absolute_path
            .file_name()
            .ok_or_else(|| AppError::storage("目标路径缺少文件名。"))?;
        let canon_parent = fs::canonicalize(parent).map_err(|err| {
            AppError::storage("目标路径父目录不存在或无权访问。").with_details(err.to_string())
        })?;
        canon_parent.join(file_name)
    };

    let (prefix, root, rel) = if let Ok(stripped) = canonical_target.strip_prefix(&canonical_media) {
        ("media", &canonical_media, stripped)
    } else if let Ok(stripped) = canonical_target.strip_prefix(&canonical_cache) {
        ("cache", &canonical_cache, stripped)
    } else {
        return Err(AppError::storage("目标路径不在应用允许的 media/ 或 cache/ 目录内。"));
    };

    let mut parts = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(os_str) => {
                let seg = os_str
                    .to_str()
                    .ok_or_else(|| AppError::storage("路径包含无法编码为 UTF-8 的字符。"))?;
                parts.push(seg);
            }
            _ => return Err(AppError::storage("检测到非法路径组件，已拒绝转换。")),
        }
    }

    if parts.is_empty() {
        return Err(AppError::storage("路径不能直接指向 media 或 cache 根目录。"));
    }

    // Ensure no symlink escape along the relative path
    verify_no_escape(root, &parts)?;

    Ok(format!("{prefix}/{}", parts.join("/")))
}

/// Writes bytes to a brand-new file using `OpenOptions::create_new(true)`.
/// Strictly fails if the destination file already exists.
pub fn write_new_file_no_overwrite(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|err| {
            if err.kind() == io::ErrorKind::AlreadyExists {
                AppError::conflict("目标文件已存在，已拒绝覆盖以保护现有数据。")
            } else {
                AppError::storage("写入本地文件失败，请检查目录权限与磁盘空间。")
                    .with_details(err.to_string())
            }
        })?;

    if let Err(err) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(path);
        return Err(
            AppError::storage("写入本地文件内容失败，请检查磁盘空间。").with_details(err.to_string()),
        );
    }

    Ok(())
}

fn create_unique_media_file(state: &AppState, ext: &str) -> AppResult<(String, PathBuf, File)> {
    let clean_ext = normalize_extension(ext)?;
    let month_bucket = Utc::now().format("%Y-%m").to_string();
    let bucket_dir = state.media_dir.join(&month_bucket);
    fs::create_dir_all(&bucket_dir)?;

    let canonical_media = ensure_dir_exists(&state.media_dir)?;
    let verified_bucket = verify_no_escape(&canonical_media, &[&month_bucket])?;

    for _ in 0..MAX_UUID_WRITE_ATTEMPTS {
        let filename = format!("{}.{clean_ext}", Uuid::new_v4().simple());
        let dest_path = verified_bucket.join(&filename);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest_path)
        {
            Ok(file) => {
                let relative = format!("media/{month_bucket}/{filename}");
                return Ok((relative, dest_path, file));
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::storage("创建媒体文件失败，请检查目录权限与磁盘空间。")
                    .with_details(err.to_string()));
            }
        }
    }

    Err(AppError::storage("无法生成唯一的媒体文件名，请重试。"))
}

/// Saves raw bytes into `media/YYYY-MM/<uuid>.<ext>` using `create_new(true)` (never overwrites),
/// returning `(relative_path, absolute_path)`.
pub fn save_bytes_to_media(
    state: &AppState,
    bytes: &[u8],
    ext: &str,
) -> AppResult<(String, PathBuf)> {
    if bytes.is_empty() {
        return Err(AppError::validation("媒体内容为空，无法保存。"));
    }

    let (relative_path, dest_path, mut file) = create_unique_media_file(state, ext)?;
    if let Err(err) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&dest_path);
        return Err(AppError::storage("保存媒体字节到本地失败，请检查磁盘空间。")
            .with_details(err.to_string()));
    }

    Ok((relative_path, dest_path))
}

/// Copies an external source file into `media/YYYY-MM/<uuid>.<ext>` using `create_new(true)`
/// (never overwrites), returning `(relative_path, absolute_path)`.
pub fn copy_file_to_media(
    state: &AppState,
    source: &Path,
    ext: &str,
) -> AppResult<(String, PathBuf)> {
    let meta = fs::metadata(source).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            AppError::not_found("源媒体文件不存在，可能已被移动或删除。")
        } else {
            AppError::storage("无法读取源媒体文件元信息。").with_details(err.to_string())
        }
    })?;

    if !meta.is_file() {
        return Err(AppError::validation("选择的路径不是有效文件。"));
    }

    let mut src_file = File::open(source).map_err(|err| {
        AppError::storage("打开源媒体文件失败，请检查文件权限。").with_details(err.to_string())
    })?;

    let (relative_path, dest_path, mut dst_file) = create_unique_media_file(state, ext)?;
    if let Err(err) = io::copy(&mut src_file, &mut dst_file).and_then(|_| dst_file.sync_all()) {
        let _ = fs::remove_file(&dest_path);
        return Err(
            AppError::storage("复制媒体文件到本地存储失败，请检查磁盘空间。")
                .with_details(err.to_string()),
        );
    }

    Ok((relative_path, dest_path))
}

/// Creates a unique subdirectory inside `cache/` for temporary video preprocessing artifacts.
pub fn create_cache_subdir(state: &AppState, prefix: &str) -> AppResult<PathBuf> {
    let canonical_cache = ensure_dir_exists(&state.cache_dir)?;

    let safe_prefix: String = prefix
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(32)
        .collect();
    let folder_prefix = if safe_prefix.is_empty() {
        "task".to_string()
    } else {
        safe_prefix
    };

    let clean_cache = strip_windows_verbatim_prefix(canonical_cache.clone());
    for _ in 0..MAX_UUID_WRITE_ATTEMPTS {
        let dir_name = format!("{folder_prefix}-{}", Uuid::new_v4().simple());
        let candidate = clean_cache.join(&dir_name);
        match fs::create_dir(&candidate) {
            Ok(()) => {
                return verify_no_escape(&canonical_cache, &[&dir_name]);
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::storage("创建临时缓存目录失败，请检查磁盘权限。")
                    .with_details(err.to_string()));
            }
        }
    }

    Err(AppError::storage("无法创建唯一的缓存子目录，请重试。"))
}
