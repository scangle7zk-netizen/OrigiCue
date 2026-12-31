//! Single-project Markdown & JSON export with safe relative media bundling and zero overwrite.
//! Owned by `rust-core`.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

use base64::Engine;
use chrono::Utc;
use serde::Serialize;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    BoardDetail, BoardFieldDef, BoardItem, BoardMapDetail, BoardMapDirection, BoardMapEdgeType,
    BoardMapNodeType, BoardMapSummary, BoardSummary, ExportFormat, ExportPackage,
    ExportPackageProject, ExportPackagePrompt, ExportResult, KnowledgeCaptureSource,
    KnowledgeCategory, KnowledgeItem, KnowledgeItemKind, KnowledgeItemStatus, LinkMetadata,
    MediaKind, ProjectCategory, ProjectDetail, ProjectLicense, ProjectVisibility, PromptModality,
    PromptSourceType, PromptVersion, SaveBoardMapPngResult,
};
use crate::state::AppState;

use super::{resolve_media_path, strip_windows_verbatim_prefix, write_new_file_no_overwrite};

/// Complete prompt bundle (metadata + all historical versions) passed to the exporter.
#[derive(Debug, Clone)]
pub struct ExportPromptBundle {
    pub prompt: ExportPackagePrompt,
}

fn sanitize_export_stem(slug: &str) -> String {
    let cleaned: String = slug
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "origicue-project".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn reject_if_symlink(path: &Path) -> AppResult<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(AppError::storage(
            "导出路径包含符号链接，出于安全考虑已拒绝写入。",
        )),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(
            AppError::storage("校验导出路径安全性失败，请检查目录权限。")
                .with_details(err.to_string()),
        ),
    }
}

fn validate_export_output_path(raw: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("导出路径不能为空。"));
    }
    if trimmed.contains('\0') {
        return Err(AppError::validation("导出路径包含非法字符。"));
    }
    if trimmed.starts_with(r"\\.\") || trimmed.starts_with(r"\\?\") {
        return Err(AppError::storage("导出路径不允许使用系统设备前缀。"));
    }

    let path = PathBuf::from(trimmed);
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppError::storage("导出路径不允许包含上级目录跳转（..）。"));
        }
    }

    Ok(path)
}

fn is_explicit_export_file(path: &Path) -> bool {
    if path.is_dir() {
        return false;
    }
    matches!(
        path.extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("md" | "markdown" | "json")
    )
}

fn create_unique_export_folder(base_dir: &Path, safe_stem: &str) -> AppResult<PathBuf> {
    reject_if_symlink(base_dir)?;
    if !base_dir.exists() {
        return Err(AppError::not_found("目标导出目录不存在，请先选择有效的本地目录。"));
    }
    if !base_dir.is_dir() {
        return Err(AppError::validation("所选导出目标不是目录。"));
    }

    let canonical_base = strip_windows_verbatim_prefix(fs::canonicalize(base_dir).map_err(|err| {
        AppError::storage("无法访问目标导出目录。").with_details(err.to_string())
    })?);

    let timestamp = Utc::now().format("%Y%m%d-%H%M%S");
    let primary = canonical_base.join(format!("{safe_stem}-export-{timestamp}"));
    if fs::create_dir(&primary).is_ok() {
        return Ok(primary);
    }

    for _ in 0..5 {
        let short_id = &Uuid::new_v4().simple().to_string()[..8];
        let fallback = canonical_base.join(format!("{safe_stem}-export-{timestamp}-{short_id}"));
        match fs::create_dir(&fallback) {
            Ok(()) => return Ok(fallback),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::storage("创建导出目录失败，请检查目标目录写入权限。")
                    .with_details(err.to_string()));
            }
        }
    }

    Err(AppError::storage("无法创建唯一的导出目录，请重试。"))
}

fn copy_referenced_media(
    state: &AppState,
    media_dir: &Path,
    rel_paths: &[String],
) -> AppResult<HashMap<String, String>> {
    let mut mapping: HashMap<String, String> = HashMap::new();
    if rel_paths.is_empty() {
        return Ok(mapping);
    }

    let mut created_media_dir = false;

    for rel in rel_paths {
        let trimmed = rel.trim();
        if trimmed.is_empty() || mapping.contains_key(trimmed) {
            continue;
        }

        let Ok(src_abs) = resolve_media_path(state, trimmed) else {
            continue;
        };
        if !src_abs.is_file() {
            continue;
        }

        if !created_media_dir {
            reject_if_symlink(media_dir)?;
            if media_dir.exists() && !media_dir.is_dir() {
                return Err(AppError::conflict("导出媒体子路径被同名文件占用，已取消导出。"));
            }
            if !media_dir.exists() {
                fs::create_dir(media_dir).map_err(|err| {
                    AppError::storage("创建导出 media 子目录失败。").with_details(err.to_string())
                })?;
            }
            created_media_dir = true;
        }

        let original_name = src_abs
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("asset.bin");
        let safe_name: String = original_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();

        let ext = Path::new(&safe_name)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("bin");
        let stem = Path::new(&safe_name)
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("asset");

        let mut chosen_name = format!("{stem}.{ext}");
        let mut dest_abs = media_dir.join(&chosen_name);
        if dest_abs.exists() {
            let suffix = &Uuid::new_v4().simple().to_string()[..8];
            chosen_name = format!("{stem}_{suffix}.{ext}");
            dest_abs = media_dir.join(&chosen_name);
        }

        let mut src_file = File::open(&src_abs).map_err(|err| {
            AppError::storage("读取待导出的本地媒体文件失败。").with_details(err.to_string())
        })?;
        let mut dst_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest_abs)
            .map_err(|err| {
                AppError::storage("写入导出媒体文件失败（已禁止覆盖现有文件）。")
                    .with_details(err.to_string())
            })?;

        if let Err(err) = io::copy(&mut src_file, &mut dst_file).and_then(|_| dst_file.sync_all()) {
            let _ = fs::remove_file(&dest_abs);
            return Err(AppError::storage("复制导出媒体文件失败。").with_details(err.to_string()));
        }

        mapping.insert(trimmed.to_string(), format!("media/{chosen_name}"));
    }

    Ok(mapping)
}

fn collect_media_paths(
    project: &ProjectDetail,
    prompts: &[ExportPromptBundle],
) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(cover) = project.summary.cover_media_path.as_deref() {
        if !cover.trim().is_empty() {
            paths.push(cover.trim().to_string());
        }
    }
    for bundle in prompts {
        for version in &bundle.prompt.versions {
            if let Some(m) = version.media_path.as_deref() {
                if !m.trim().is_empty() {
                    paths.push(m.trim().to_string());
                }
            }
            if let Some(t) = version.thumbnail_path.as_deref() {
                if !t.trim().is_empty() {
                    paths.push(t.trim().to_string());
                }
            }
        }
    }
    paths
}

fn rewrite_version_for_export(
    version: &PromptVersion,
    media_map: &HashMap<String, String>,
) -> PromptVersion {
    let mut cloned = version.clone();
    if let Some(ref rel) = cloned.media_path {
        if let Some(mapped) = media_map.get(rel.trim()) {
            cloned.media_path = Some(mapped.clone());
        }
    }
    if let Some(ref rel) = cloned.thumbnail_path {
        if let Some(mapped) = media_map.get(rel.trim()) {
            cloned.thumbnail_path = Some(mapped.clone());
        }
    }
    // Export files must stay portable and never leak local absolute paths
    cloned.media_absolute_path = None;
    cloned.thumbnail_absolute_path = None;
    cloned
}

fn build_export_package(
    project: &ProjectDetail,
    prompts: &[ExportPromptBundle],
    media_map: &HashMap<String, String>,
    exported_at: &str,
) -> ExportPackage {
    let mapped_cover = project
        .summary
        .cover_media_path
        .as_deref()
        .map(|rel| media_map.get(rel.trim()).cloned().unwrap_or_else(|| rel.to_string()));

    let export_prompts: Vec<ExportPackagePrompt> = prompts
        .iter()
        .map(|bundle| {
            let mut item = bundle.prompt.clone();
            item.versions = item
                .versions
                .iter()
                .map(|v| rewrite_version_for_export(v, media_map))
                .collect();
            item
        })
        .collect();

    ExportPackage {
        schema_version: "1.0".to_string(),
        exported_at: exported_at.to_string(),
        source: "OrigiCue-Desktop".to_string(),
        project: ExportPackageProject {
            name: project.summary.name.clone(),
            slug: project.summary.slug.clone(),
            description: project.summary.description.clone(),
            readme: project.readme.clone(),
            category: project.summary.category,
            tags: project.summary.tags.clone(),
            visibility: project.summary.visibility,
            is_open_source: project.summary.is_open_source,
            license: project.summary.license,
            cover_media_path: mapped_cover,
            created_at: project.summary.created_at.clone(),
            updated_at: project.summary.updated_at.clone(),
        },
        prompts: export_prompts,
    }
}

fn project_category_label(category: ProjectCategory) -> &'static str {
    match category {
        ProjectCategory::AiArt => "AI 绘画",
        ProjectCategory::AiVideo => "AI 视频",
        ProjectCategory::AgentDev => "Agent 开发",
        ProjectCategory::General => "综合",
    }
}

fn project_visibility_label(visibility: ProjectVisibility) -> &'static str {
    match visibility {
        ProjectVisibility::Private => "私有",
        ProjectVisibility::Public => "公开",
    }
}

fn project_license_label(license: ProjectLicense) -> &'static str {
    match license {
        ProjectLicense::Mit => "MIT",
        ProjectLicense::CcBy4 => "CC-BY-4.0",
        ProjectLicense::Cc0 => "CC0",
        ProjectLicense::AllRightsReserved => "All-Rights-Reserved",
    }
}

fn prompt_modality_label(modality: PromptModality) -> &'static str {
    match modality {
        PromptModality::Image => "图像",
        PromptModality::Video => "视频",
        PromptModality::Text => "文本",
        PromptModality::System => "系统提示词",
    }
}

fn prompt_source_type_label(source_type: PromptSourceType) -> &'static str {
    match source_type {
        PromptSourceType::Manual => "手动编写",
        PromptSourceType::ReverseImage => "图片反推",
        PromptSourceType::ReverseVideo => "视频反推",
    }
}

/// Renders a portable Markdown document from an `ExportPackage`.
pub fn render_project_markdown(pkg: &ExportPackage) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", pkg.project.name));

    if !pkg.project.description.trim().is_empty() {
        out.push_str(&format!("> {}\n\n", pkg.project.description.trim()));
    }

    out.push_str("## 项目概览\n\n");
    out.push_str(&format!("- **标识 (Slug)**: `{}`\n", pkg.project.slug));
    out.push_str(&format!(
        "- **分类**: {}\n",
        project_category_label(pkg.project.category)
    ));
    out.push_str(&format!(
        "- **可见性**: {}\n",
        project_visibility_label(pkg.project.visibility)
    ));
    out.push_str(&format!(
        "- **开源状态**: {}\n",
        if pkg.project.is_open_source { "是" } else { "否" }
    ));
    out.push_str(&format!(
        "- **协议**: `{}`\n",
        project_license_label(pkg.project.license)
    ));
    if !pkg.project.tags.is_empty() {
        out.push_str(&format!("- **标签**: {}\n", pkg.project.tags.join(", ")));
    }
    if let Some(ref cover) = pkg.project.cover_media_path {
        out.push_str(&format!("- **封面素材**: `{cover}`\n"));
    }
    out.push_str(&format!("- **导出时间**: `{}`\n\n", pkg.exported_at));

    if !pkg.project.readme.trim().is_empty() {
        out.push_str("## README\n\n");
        out.push_str(pkg.project.readme.trim());
        out.push_str("\n\n");
    }

    out.push_str(&format!("## 提示词资产（共 {} 条）\n\n", pkg.prompts.len()));

    for (idx, prompt) in pkg.prompts.iter().enumerate() {
        out.push_str(&format!("### {}. {}\n\n", idx + 1, prompt.title));
        out.push_str(&format!(
            "- **模态**: {} | **目标模型**: `{}` | **来源**: {} | **最新版本**: `v{}`\n",
            prompt_modality_label(prompt.modality),
            if prompt.target_model.trim().is_empty() {
                "通用"
            } else {
                prompt.target_model.trim()
            },
            prompt_source_type_label(prompt.source_type),
            prompt.latest_version_number
        ));
        if !prompt.tags.is_empty() {
            out.push_str(&format!("- **标签**: {}\n", prompt.tags.join(", ")));
        }
        out.push('\n');

        if let Some(latest) = prompt.versions.first() {
            if let Some(ref media_path) = latest.media_path {
                out.push_str(&format!("**关联素材**: `{media_path}`\n\n"));
            }
            if !latest.prompt_en.trim().is_empty() {
                out.push_str("#### 英文提示词 (Prompt EN)\n\n```text\n");
                out.push_str(latest.prompt_en.trim());
                out.push_str("\n```\n\n");
            }
            if !latest.prompt_zh.trim().is_empty() {
                out.push_str("#### 中文提示词 (Prompt ZH)\n\n```text\n");
                out.push_str(latest.prompt_zh.trim());
                out.push_str("\n```\n\n");
            }
            if !latest.negative_prompt.trim().is_empty() {
                out.push_str("#### 负向提示词 (Negative Prompt)\n\n```text\n");
                out.push_str(latest.negative_prompt.trim());
                out.push_str("\n```\n\n");
            }
            if !latest.system_prompt.trim().is_empty() {
                out.push_str("#### 系统提示词 (System Prompt)\n\n```text\n");
                out.push_str(latest.system_prompt.trim());
                out.push_str("\n```\n\n");
            }

            let tags = &latest.structured_tags;
            let tag_rows = [
                ("主体与动作", tags.subject.as_deref()),
                ("艺术风格", tags.style.as_deref()),
                ("构图与景别", tags.composition.as_deref()),
                ("光线与布光", tags.lighting.as_deref()),
                ("色彩与调色", tags.color.as_deref()),
                ("镜头与运镜", tags.camera_motion.as_deref()),
                ("画质与细节", tags.quality.as_deref()),
                ("材质肌理", tags.material.as_deref()),
                ("氛围情绪", tags.mood.as_deref()),
                ("场景环境", tags.environment.as_deref()),
            ];
            let populated: Vec<(&str, &str)> = tag_rows
                .into_iter()
                .filter_map(|(label, value)| {
                    value
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(|v| (label, v))
                })
                .collect();
            if !populated.is_empty() {
                out.push_str("#### 结构化拆解\n\n| 维度 | 内容 |\n|---|---|\n");
                for (label, val) in populated {
                    let escaped = val.replace('|', "\\|").replace('\n', " ");
                    out.push_str(&format!("| {label} | {escaped} |\n"));
                }
                out.push('\n');
            }

            if let Some(ref presets) = latest.target_presets {
                let preset_rows = [
                    ("Midjourney", presets.midjourney.as_deref()),
                    ("Stable Diffusion / Flux", presets.stable_diffusion.as_deref()),
                    ("Sora", presets.sora.as_deref()),
                    ("Veo / Runway", presets.veo.as_deref()),
                ];
                let non_empty_presets: Vec<(&str, &str)> = preset_rows
                    .into_iter()
                    .filter_map(|(label, value)| {
                        value
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .map(|v| (label, v))
                    })
                    .collect();
                if !non_empty_presets.is_empty() {
                    out.push_str("#### 目标平台预设\n\n");
                    for (label, val) in non_empty_presets {
                        out.push_str(&format!("- **{label}**: `{val}`\n"));
                    }
                    out.push('\n');
                }
            }
        }

        if !prompt.versions.is_empty() {
            out.push_str("#### 版本历史\n\n| 版本 | 变更说明 | 模型 | 创建时间 |\n|---|---|---|---|\n");
            for v in &prompt.versions {
                let note = if v.changelog.trim().is_empty() {
                    "—".to_string()
                } else {
                    v.changelog.trim().replace('|', "\\|").replace('\n', " ")
                };
                let model = v.model_used.as_deref().unwrap_or("—");
                out.push_str(&format!(
                    "| v{} | {} | {} | {} |\n",
                    v.version_number, note, model, v.created_at
                ));
            }
            out.push('\n');
        }
    }

    out
}

/// Exports a single project to Markdown or JSON.
///
/// - When `output_path` is `None`: generates the content in memory (`written_path = None`).
/// - When `output_path` points to a directory: creates a brand-new unique export folder inside it,
///   copies referenced media to `<export_folder>/media/`, and writes `<slug>.md|json` with `create_new(true)`.
/// - When `output_path` points to an explicit `.md`/`.json` file path: refuses to overwrite if the file
///   already exists, writes the file with `create_new(true)`, and bundles referenced media into a sibling
///   `<stem>_media/` folder without overwriting existing files.
pub fn export_project_package(
    state: &AppState,
    project: &ProjectDetail,
    prompts: &[ExportPromptBundle],
    format: ExportFormat,
    output_path: Option<&str>,
) -> AppResult<ExportResult> {
    let safe_stem = sanitize_export_stem(&project.summary.slug);
    let ext = match format {
        ExportFormat::Markdown => "md",
        ExportFormat::Json => "json",
    };
    let filename = format!("{safe_stem}.{ext}");
    let exported_at = Utc::now().to_rfc3339();

    let trimmed_out = output_path.map(str::trim).filter(|s| !s.is_empty());

    let Some(raw_output) = trimmed_out else {
        let pkg = build_export_package(project, prompts, &HashMap::new(), &exported_at);
        let content = match format {
            ExportFormat::Markdown => render_project_markdown(&pkg),
            ExportFormat::Json => serde_json::to_string_pretty(&pkg)?,
        };
        return Ok(ExportResult {
            format,
            filename,
            written_path: None,
            content,
        });
    };

    let target_path = validate_export_output_path(raw_output)?;
    let media_sources = collect_media_paths(project, prompts);

    let (main_file_path, media_map) = if is_explicit_export_file(&target_path) {
        reject_if_symlink(&target_path)?;
        if target_path.exists() {
            return Err(AppError::conflict(
                "目标导出文件已存在，为避免覆盖现有数据请更换文件名或选择目录。",
            ));
        }
        let parent = target_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| AppError::validation("导出文件路径缺少有效的父目录。"))?;
        reject_if_symlink(parent)?;
        if !parent.exists() || !parent.is_dir() {
            return Err(AppError::not_found("导出文件的父目录不存在。"));
        }

        let canonical_parent =
            strip_windows_verbatim_prefix(fs::canonicalize(parent).map_err(|err| {
                AppError::storage("无法访问导出文件的父目录。").with_details(err.to_string())
            })?);
        let file_name = target_path
            .file_name()
            .ok_or_else(|| AppError::validation("导出路径缺少有效文件名。"))?;
        let safe_target_file = canonical_parent.join(file_name);
        reject_if_symlink(&safe_target_file)?;

        let file_stem = target_path
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&safe_stem);
        let sibling_media_dir = canonical_parent.join(format!("{file_stem}_media"));
        reject_if_symlink(&sibling_media_dir)?;
        let map = copy_referenced_media(state, &sibling_media_dir, &media_sources)?;
        let adjusted_map: HashMap<String, String> = map
            .into_iter()
            .map(|(k, v)| {
                let rel_name = v.strip_prefix("media/").unwrap_or(&v);
                (k, format!("{file_stem}_media/{rel_name}"))
            })
            .collect();
        (safe_target_file, adjusted_map)
    } else {
        let export_folder = create_unique_export_folder(&target_path, &safe_stem)?;
        let media_subdir = export_folder.join("media");
        let map = copy_referenced_media(state, &media_subdir, &media_sources)?;
        (export_folder.join(&filename), map)
    };

    let pkg = build_export_package(project, prompts, &media_map, &exported_at);
    let content = match format {
        ExportFormat::Markdown => render_project_markdown(&pkg),
        ExportFormat::Json => serde_json::to_string_pretty(&pkg)?,
    };

    write_new_file_no_overwrite(&main_file_path, content.as_bytes())?;

    let final_filename = main_file_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&filename)
        .to_string();

    Ok(ExportResult {
        format,
        filename: final_filename,
        written_path: Some(main_file_path.to_string_lossy().into_owned()),
        content,
    })
}

// --- Personal Knowledge Base Export (Markdown & JSON) ---

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeExportMedia {
    id: String,
    media_path: String,
    media_type: MediaKind,
    sort_order: i32,
    created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeExportLinkMetadata {
    title: Option<String>,
    description: Option<String>,
    site_name: Option<String>,
    image_media_path: Option<String>,
    canonical_url: Option<String>,
    fetched_at: Option<String>,
    status: crate::models::LinkMetadataStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeExportItem {
    id: String,
    kind: KnowledgeItemKind,
    title: String,
    content: String,
    summary: String,
    source_url: Option<String>,
    link_metadata: Option<KnowledgeExportLinkMetadata>,
    status: KnowledgeItemStatus,
    category_id: Option<String>,
    category_name: Option<String>,
    tags: Vec<String>,
    media: Vec<KnowledgeExportMedia>,
    captured_via: KnowledgeCaptureSource,
    pinned: bool,
    favorite: bool,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeExportPackage {
    schema_version: String,
    exported_at: String,
    source: String,
    categories: Vec<KnowledgeCategory>,
    items: Vec<KnowledgeExportItem>,
}

fn knowledge_kind_label(kind: KnowledgeItemKind) -> &'static str {
    match kind {
        KnowledgeItemKind::Note => "笔记",
        KnowledgeItemKind::Link => "链接",
        KnowledgeItemKind::Image => "图片",
        KnowledgeItemKind::Video => "视频",
        KnowledgeItemKind::Prompt => "提示词",
        KnowledgeItemKind::Mixed => "图文混排",
    }
}

fn knowledge_status_label(status: KnowledgeItemStatus) -> &'static str {
    match status {
        KnowledgeItemStatus::Inbox => "灵感箱",
        KnowledgeItemStatus::Organized => "已整理",
        KnowledgeItemStatus::Archived => "已归档",
    }
}

fn knowledge_capture_source_label(source: KnowledgeCaptureSource) -> &'static str {
    match source {
        KnowledgeCaptureSource::QuickWindow => "速记小窗",
        KnowledgeCaptureSource::MainBar => "主收集栏",
        KnowledgeCaptureSource::Dropzone => "悬浮投递窗",
        KnowledgeCaptureSource::DragDrop => "拖拽导入",
        KnowledgeCaptureSource::ReverseResult => "反推收藏",
        KnowledgeCaptureSource::BrowserExtension => "浏览器扩展",
    }
}

fn collect_knowledge_media_paths(items: &[KnowledgeItem]) -> Vec<String> {
    let mut paths = Vec::new();
    for item in items {
        for m in &item.media {
            if !m.media_path.trim().is_empty() {
                paths.push(m.media_path.trim().to_string());
            }
        }
        if let Some(ref meta) = item.link_metadata {
            if let Some(ref img) = meta.image_media_path {
                if !img.trim().is_empty() {
                    paths.push(img.trim().to_string());
                }
            }
        }
    }
    paths
}

fn rewrite_link_meta_for_export(
    meta: &LinkMetadata,
    media_map: &HashMap<String, String>,
) -> KnowledgeExportLinkMetadata {
    let mapped_img = meta.image_media_path.as_deref().map(|rel| {
        media_map
            .get(rel.trim())
            .cloned()
            .unwrap_or_else(|| rel.to_string())
    });
    KnowledgeExportLinkMetadata {
        title: meta.title.clone(),
        description: meta.description.clone(),
        site_name: meta.site_name.clone(),
        image_media_path: mapped_img,
        canonical_url: meta.canonical_url.clone(),
        fetched_at: meta.fetched_at.clone(),
        status: meta.status,
    }
}

fn build_knowledge_export_package(
    items: &[KnowledgeItem],
    categories: &[KnowledgeCategory],
    media_map: &HashMap<String, String>,
    exported_at: &str,
) -> KnowledgeExportPackage {
    let export_items = items
        .iter()
        .map(|item| {
            let media = item
                .media
                .iter()
                .map(|m| KnowledgeExportMedia {
                    id: m.id.clone(),
                    media_path: media_map
                        .get(m.media_path.trim())
                        .cloned()
                        .unwrap_or_else(|| m.media_path.clone()),
                    media_type: m.media_type,
                    sort_order: m.sort_order,
                    created_at: m.created_at.clone(),
                })
                .collect();
            let link_metadata = item
                .link_metadata
                .as_ref()
                .map(|meta| rewrite_link_meta_for_export(meta, media_map));
            KnowledgeExportItem {
                id: item.id.clone(),
                kind: item.kind,
                title: item.title.clone(),
                content: item.content.clone(),
                summary: item.summary.clone(),
                source_url: item.source_url.clone(),
                link_metadata,
                status: item.status,
                category_id: item.category_id.clone(),
                category_name: item.category_name.clone(),
                tags: item.tags.iter().map(|t| t.name.clone()).collect(),
                media,
                captured_via: item.captured_via,
                pinned: item.pinned,
                favorite: item.favorite,
                created_at: item.created_at.clone(),
                updated_at: item.updated_at.clone(),
            }
        })
        .collect();

    KnowledgeExportPackage {
        schema_version: "1.0".to_string(),
        exported_at: exported_at.to_string(),
        source: "OrigiCue-Desktop".to_string(),
        categories: categories.to_vec(),
        items: export_items,
    }
}

/// Renders portable Markdown for a set of knowledge items (without local absolute paths).
pub fn render_knowledge_markdown(
    items: &[KnowledgeItem],
    categories: &[KnowledgeCategory],
    media_map: &HashMap<String, String>,
    exported_at: &str,
) -> String {
    let pkg = build_knowledge_export_package(items, categories, media_map, exported_at);
    let mut out = String::new();
    out.push_str("# OrigiCue 溯词 — 个人知识库导出\n\n");
    out.push_str(&format!("- **导出时间**: `{}`\n", pkg.exported_at));
    out.push_str(&format!("- **条目总数**: {}\n", pkg.items.len()));
    out.push_str(&format!("- **分类数量**: {}\n\n", pkg.categories.len()));

    for (idx, item) in pkg.items.iter().enumerate() {
        let heading = if item.title.trim().is_empty() {
            format!("未命名条目 #{}", idx + 1)
        } else {
            item.title.trim().to_string()
        };
        out.push_str(&format!("## {}. {}\n\n", idx + 1, heading));
        let cat_label = item.category_name.as_deref().unwrap_or("未分类");
        out.push_str(&format!(
            "- **类型**: {} | **状态**: {} | **分类**: {} | **来源**: {}\n",
            knowledge_kind_label(item.kind),
            knowledge_status_label(item.status),
            cat_label,
            knowledge_capture_source_label(item.captured_via)
        ));
        if item.pinned || item.favorite {
            let mut flags = Vec::new();
            if item.pinned {
                flags.push("置顶");
            }
            if item.favorite {
                flags.push("收藏");
            }
            out.push_str(&format!("- **标记**: {}\n", flags.join(" / ")));
        }
        if !item.tags.is_empty() {
            out.push_str(&format!("- **标签**: {}\n", item.tags.join(", ")));
        }
        if let Some(ref url) = item.source_url {
            out.push_str(&format!("- **来源链接**: {url}\n"));
        }
        out.push_str(&format!(
            "- **创建时间**: `{}` | **更新时间**: `{}`\n\n",
            item.created_at, item.updated_at
        ));

        if !item.summary.trim().is_empty() {
            out.push_str(&format!("> **摘要**: {}\n\n", item.summary.trim()));
        }

        if let Some(ref meta) = item.link_metadata {
            if let Some(ref desc) = meta.description {
                if !desc.trim().is_empty() {
                    out.push_str(&format!("**链接简介**: {}\n\n", desc.trim()));
                }
            }
            if let Some(ref img_rel) = meta.image_media_path {
                out.push_str(&format!("![链接封面]({img_rel})\n\n"));
            }
        }

        if !item.content.trim().is_empty() {
            out.push_str(item.content.trim());
            out.push_str("\n\n");
        }

        if !item.media.is_empty() {
            out.push_str("### 关联媒体\n\n");
            for m in &item.media {
                match m.media_type {
                    MediaKind::Image => out.push_str(&format!("![图片附件]({})\n", m.media_path)),
                    MediaKind::Video => out.push_str(&format!("- 视频附件: `{}`\n", m.media_path)),
                }
            }
            out.push('\n');
        }

        out.push_str("---\n\n");
    }

    out
}

/// Exports knowledge items (full, by category, or filtered) as Markdown or JSON.
/// Uses `create_new(true)` + symlink protection and bundles referenced media into safe relative paths.
pub fn export_knowledge_package(
    state: &AppState,
    items: &[KnowledgeItem],
    categories: &[KnowledgeCategory],
    format: ExportFormat,
    output_path: Option<&str>,
) -> AppResult<ExportResult> {
    let safe_stem = "origicue-knowledge";
    let ext = match format {
        ExportFormat::Markdown => "md",
        ExportFormat::Json => "json",
    };
    let filename = format!("{safe_stem}.{ext}");
    let exported_at = Utc::now().to_rfc3339();

    let trimmed_out = output_path.map(str::trim).filter(|s| !s.is_empty());

    let Some(raw_output) = trimmed_out else {
        let empty_map = HashMap::new();
        let content = match format {
            ExportFormat::Markdown => {
                render_knowledge_markdown(items, categories, &empty_map, &exported_at)
            }
            ExportFormat::Json => {
                let pkg =
                    build_knowledge_export_package(items, categories, &empty_map, &exported_at);
                serde_json::to_string_pretty(&pkg)?
            }
        };
        return Ok(ExportResult {
            format,
            filename,
            written_path: None,
            content,
        });
    };

    let target_path = validate_export_output_path(raw_output)?;
    let media_sources = collect_knowledge_media_paths(items);

    let (main_file_path, media_map) = if is_explicit_export_file(&target_path) {
        reject_if_symlink(&target_path)?;
        if target_path.exists() {
            return Err(AppError::conflict(
                "目标导出文件已存在，为避免覆盖现有数据请更换文件名或选择目录。",
            ));
        }
        let parent = target_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| AppError::validation("导出文件路径缺少有效的父目录。"))?;
        reject_if_symlink(parent)?;
        if !parent.exists() || !parent.is_dir() {
            return Err(AppError::not_found("导出文件的父目录不存在。"));
        }

        let canonical_parent =
            strip_windows_verbatim_prefix(fs::canonicalize(parent).map_err(|err| {
                AppError::storage("无法访问导出文件的父目录。").with_details(err.to_string())
            })?);
        let file_name = target_path
            .file_name()
            .ok_or_else(|| AppError::validation("导出路径缺少有效文件名。"))?;
        let safe_target_file = canonical_parent.join(file_name);
        reject_if_symlink(&safe_target_file)?;

        let file_stem = target_path
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(safe_stem);
        let sibling_media_dir = canonical_parent.join(format!("{file_stem}_media"));
        reject_if_symlink(&sibling_media_dir)?;
        let map = copy_referenced_media(state, &sibling_media_dir, &media_sources)?;
        let adjusted_map: HashMap<String, String> = map
            .into_iter()
            .map(|(k, v)| {
                let rel_name = v.strip_prefix("media/").unwrap_or(&v);
                (k, format!("{file_stem}_media/{rel_name}"))
            })
            .collect();
        (safe_target_file, adjusted_map)
    } else {
        let export_folder = create_unique_export_folder(&target_path, safe_stem)?;
        let media_subdir = export_folder.join("media");
        let map = copy_referenced_media(state, &media_subdir, &media_sources)?;
        (export_folder.join(&filename), map)
    };

    let content = match format {
        ExportFormat::Markdown => {
            render_knowledge_markdown(items, categories, &media_map, &exported_at)
        }
        ExportFormat::Json => {
            let pkg = build_knowledge_export_package(items, categories, &media_map, &exported_at);
            serde_json::to_string_pretty(&pkg)?
        }
    };

    write_new_file_no_overwrite(&main_file_path, content.as_bytes())?;

    let final_filename = main_file_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&filename)
        .to_string();

    Ok(ExportResult {
        format,
        filename: final_filename,
        written_path: Some(main_file_path.to_string_lossy().into_owned()),
        content,
    })
}

// --- Custom Boards & Series Maps Export (Markdown + Mermaid, JSON, PNG) ---

const PNG_MAGIC_BYTES: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MAX_BOARD_MAP_PNG_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardExportItem {
    id: String,
    board_id: String,
    title: String,
    subtitle: String,
    summary: String,
    cover_media_path: Option<String>,
    field_values: HashMap<String, serde_json::Value>,
    tags: Vec<String>,
    linked_knowledge_ids: Vec<String>,
    pinned: bool,
    favorite: bool,
    sort_order: i32,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardExportMap {
    map: BoardMapSummary,
    nodes: Vec<crate::models::BoardMapNode>,
    edges: Vec<crate::models::BoardMapEdge>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardExportPackage {
    schema_version: String,
    exported_at: String,
    source: String,
    board: BoardSummary,
    items: Vec<BoardExportItem>,
    maps: Vec<BoardExportMap>,
}

fn board_edge_type_label(edge_type: BoardMapEdgeType) -> &'static str {
    match edge_type {
        BoardMapEdgeType::Sequel => "续集",
        BoardMapEdgeType::Prequel => "前传",
        BoardMapEdgeType::Spinoff => "外传/衍生",
        BoardMapEdgeType::Order => "推荐顺序",
        BoardMapEdgeType::Related => "关联",
        BoardMapEdgeType::Custom => "自定义",
    }
}

fn collect_board_media_paths(items: &[BoardItem]) -> Vec<String> {
    let mut paths = Vec::new();
    for item in items {
        if let Some(ref rel) = item.cover_media_path {
            if !rel.trim().is_empty() {
                paths.push(rel.trim().to_string());
            }
        }
    }
    paths
}

fn build_board_export_package(
    board: &BoardDetail,
    items: &[BoardItem],
    maps: &[BoardMapDetail],
    media_map: &HashMap<String, String>,
    exported_at: &str,
) -> BoardExportPackage {
    let export_items = items
        .iter()
        .map(|item| {
            let mapped_cover = item.cover_media_path.as_deref().map(|rel| {
                media_map
                    .get(rel.trim())
                    .cloned()
                    .unwrap_or_else(|| rel.to_string())
            });
            BoardExportItem {
                id: item.id.clone(),
                board_id: item.board_id.clone(),
                title: item.title.clone(),
                subtitle: item.subtitle.clone(),
                summary: item.summary.clone(),
                cover_media_path: mapped_cover,
                field_values: item.field_values.clone(),
                tags: item.tags.clone(),
                linked_knowledge_ids: item.linked_knowledge_ids.clone(),
                pinned: item.pinned,
                favorite: item.favorite,
                sort_order: item.sort_order,
                created_at: item.created_at.clone(),
                updated_at: item.updated_at.clone(),
            }
        })
        .collect();

    let export_maps = maps
        .iter()
        .map(|m| BoardExportMap {
            map: m.map.clone(),
            nodes: m.nodes.clone(),
            edges: m.edges.clone(),
        })
        .collect();

    BoardExportPackage {
        schema_version: "1.0".to_string(),
        exported_at: exported_at.to_string(),
        source: "OrigiCue-Desktop".to_string(),
        board: board.summary.clone(),
        items: export_items,
        maps: export_maps,
    }
}

fn format_field_value_md(def: &BoardFieldDef, value: Option<&serde_json::Value>) -> String {
    let Some(val) = value else {
        return "—".to_string();
    };
    if val.is_null() {
        return "—".to_string();
    }
    match val {
        serde_json::Value::String(s) => {
            if let Some(opt) = def.options.iter().find(|o| o.value == *s) {
                opt.label.clone()
            } else {
                s.replace('|', "\\|").replace('\n', " ")
            }
        }
        serde_json::Value::Number(n) => {
            if let Some(ref unit) = def.counter_unit {
                format!("{n}{unit}")
            } else if let Some(max) = def.rating_max {
                format!("{n}/{max}")
            } else {
                n.to_string()
            }
        }
        serde_json::Value::Array(arr) => {
            let joined: Vec<String> = arr
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|s| s.replace('|', "\\|"))
                .collect();
            if joined.is_empty() {
                "—".to_string()
            } else {
                joined.join(", ")
            }
        }
        serde_json::Value::Bool(b) => if *b { "是" } else { "否" }.to_string(),
        other => other.to_string().replace('|', "\\|"),
    }
}

fn sanitize_mermaid_id(raw: &str, idx: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(36)
        .collect();
    if cleaned.is_empty() {
        format!("N_{idx}")
    } else {
        format!("N_{cleaned}")
    }
}

fn escape_mermaid_label(raw: &str) -> String {
    raw.trim()
        .replace('"', "'")
        .replace(['\r', '\n'], " ")
}

/// Renders a portable Markdown document for a custom board including stats summary,
/// items table, and Mermaid flowcharts for every series map (zero local absolute paths).
pub fn render_board_markdown(
    board: &BoardDetail,
    items: &[BoardItem],
    maps: &[BoardMapDetail],
    media_map: &HashMap<String, String>,
    exported_at: &str,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", board.summary.name));
    if !board.summary.description.trim().is_empty() {
        out.push_str(&format!("> {}\n\n", board.summary.description.trim()));
    }

    // Stats summary
    out.push_str("## 统计概览\n\n");
    out.push_str(&format!("- **总条目数**: {}\n", items.len()));
    out.push_str(&format!("- **系列导图数**: {}\n", maps.len()));

    if let Some(status_field) = board.summary.fields.iter().find(|f| f.is_primary_status) {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for item in items {
            let key = item
                .field_values
                .get(&status_field.id)
                .and_then(serde_json::Value::as_str)
                .unwrap_or("__unset__");
            *counts.entry(key.to_string()).or_insert(0) += 1;
        }
        let mut parts = Vec::new();
        for opt in &status_field.options {
            let cnt = counts.get(&opt.value).copied().unwrap_or(0);
            parts.push(format!("{} {}", opt.label, cnt));
        }
        if let Some(unset) = counts.get("__unset__") {
            if *unset > 0 {
                parts.push(format!("未设置 {unset}"));
            }
        }
        if !parts.is_empty() {
            out.push_str(&format!(
                "- **{}分布**: {}\n",
                status_field.name,
                parts.join(" / ")
            ));
        }
    }

    if let Some(counter_field) = board.summary.fields.iter().find(|f| f.is_primary_counter) {
        let total_counter: i64 = items
            .iter()
            .filter_map(|item| item.field_values.get(&counter_field.id))
            .filter_map(serde_json::Value::as_i64)
            .sum();
        let unit = counter_field.counter_unit.as_deref().unwrap_or("");
        out.push_str(&format!(
            "- **{}累计**: {}{}\n",
            counter_field.name, total_counter, unit
        ));
    }
    out.push_str(&format!("- **导出时间**: `{exported_at}`\n\n"));

    // Items table
    out.push_str(&format!("## 条目清单（共 {} 条）\n\n", items.len()));
    if !items.is_empty() {
        let table_fields: Vec<&BoardFieldDef> = board
            .summary
            .fields
            .iter()
            .filter(|f| f.show_on_card)
            .take(6)
            .collect();

        out.push_str("| 标题 |");
        for f in &table_fields {
            out.push_str(&format!(" {} |", f.name.replace('|', "\\|")));
        }
        out.push_str(" 标签 |\n|---|");
        for _ in &table_fields {
            out.push_str("---|");
        }
        out.push_str("---|\n");

        for item in items {
            let safe_title = item.title.replace('|', "\\|").replace('\n', " ");
            out.push_str(&format!("| {safe_title} |"));
            for f in &table_fields {
                let cell = format_field_value_md(f, item.field_values.get(&f.id));
                out.push_str(&format!(" {cell} |"));
            }
            let tags_cell = if item.tags.is_empty() {
                "—".to_string()
            } else {
                item.tags.join(", ").replace('|', "\\|")
            };
            out.push_str(&format!(" {tags_cell} |\n"));
        }
        out.push('\n');

        // Detailed covers / summaries
        for item in items {
            let mapped_cover = item.cover_media_path.as_deref().map(|rel| {
                media_map
                    .get(rel.trim())
                    .cloned()
                    .unwrap_or_else(|| rel.to_string())
            });
            if !item.summary.trim().is_empty() || mapped_cover.is_some() {
                out.push_str(&format!("### {}\n\n", item.title));
                if !item.subtitle.trim().is_empty() {
                    out.push_str(&format!("*{}*\n\n", item.subtitle.trim()));
                }
                if let Some(cover) = mapped_cover {
                    out.push_str(&format!("![封面]({cover})\n\n"));
                }
                if !item.summary.trim().is_empty() {
                    out.push_str(&format!("{}\n\n", item.summary.trim()));
                }
            }
        }
    }

    // Series maps with Mermaid flowcharts
    if !maps.is_empty() {
        out.push_str(&format!("## 系列导图（共 {} 张）\n\n", maps.len()));
        for map_detail in maps {
            out.push_str(&format!("### {}\n\n", map_detail.map.name));
            if !map_detail.map.description.trim().is_empty() {
                out.push_str(&format!("> {}\n\n", map_detail.map.description.trim()));
            }
            let dir_str = match map_detail.map.direction {
                BoardMapDirection::Lr => "LR",
                BoardMapDirection::Tb => "TB",
            };

            let mut id_map: HashMap<&str, String> = HashMap::new();
            let mut label_map: HashMap<&str, String> = HashMap::new();
            for (idx, node) in map_detail.nodes.iter().enumerate() {
                let mid = sanitize_mermaid_id(&node.id, idx);
                let display_label = match node.node_type {
                    BoardMapNodeType::Item => node
                        .item_id
                        .as_deref()
                        .and_then(|iid| map_detail.items_by_id.get(iid))
                        .map(|i| i.title.as_str())
                        .unwrap_or(node.label.as_str()),
                    BoardMapNodeType::Group | BoardMapNodeType::Note => node.label.as_str(),
                };
                id_map.insert(node.id.as_str(), mid);
                label_map.insert(node.id.as_str(), escape_mermaid_label(display_label));
            }

            out.push_str(&format!("```mermaid\nflowchart {dir_str}\n"));

            // Subgraphs for group nodes
            for group in map_detail
                .nodes
                .iter()
                .filter(|n| n.node_type == BoardMapNodeType::Group)
            {
                let gid = &id_map[group.id.as_str()];
                let glabel = &label_map[group.id.as_str()];
                out.push_str(&format!("  subgraph {gid}[\"{glabel}\"]\n"));
                for child in map_detail
                    .nodes
                    .iter()
                    .filter(|n| n.parent_group_id.as_deref() == Some(group.id.as_str()))
                {
                    let cid = &id_map[child.id.as_str()];
                    let clabel = &label_map[child.id.as_str()];
                    if child.node_type == BoardMapNodeType::Note {
                        out.push_str(&format!("    {cid}(\"{clabel}\")\n"));
                    } else {
                        out.push_str(&format!("    {cid}[\"{clabel}\"]\n"));
                    }
                }
                out.push_str("  end\n");
            }

            // Ungrouped item & note nodes
            for node in map_detail.nodes.iter().filter(|n| {
                n.node_type != BoardMapNodeType::Group && n.parent_group_id.is_none()
            }) {
                let nid = &id_map[node.id.as_str()];
                let nlabel = &label_map[node.id.as_str()];
                if node.node_type == BoardMapNodeType::Note {
                    out.push_str(&format!("  {nid}(\"{nlabel}\")\n"));
                } else {
                    out.push_str(&format!("  {nid}[\"{nlabel}\"]\n"));
                }
            }

            // Edges
            for edge in &map_detail.edges {
                let Some(src) = id_map.get(edge.source_node_id.as_str()) else {
                    continue;
                };
                let Some(dst) = id_map.get(edge.target_node_id.as_str()) else {
                    continue;
                };
                let edge_text = if edge.label.trim().is_empty() {
                    board_edge_type_label(edge.edge_type).to_string()
                } else {
                    escape_mermaid_label(&edge.label)
                };
                out.push_str(&format!("  {src} -->|\"{edge_text}\"| {dst}\n"));
            }
            out.push_str("```\n\n");

            if !map_detail.edges.is_empty() {
                out.push_str("#### 关系清单\n\n| 起点 | 关系 | 终点 |\n|---|---|---|\n");
                for edge in &map_detail.edges {
                    let src_name = label_map
                        .get(edge.source_node_id.as_str())
                        .map(String::as_str)
                        .unwrap_or(&edge.source_node_id);
                    let dst_name = label_map
                        .get(edge.target_node_id.as_str())
                        .map(String::as_str)
                        .unwrap_or(&edge.target_node_id);
                    let rel_label = if edge.label.trim().is_empty() {
                        board_edge_type_label(edge.edge_type).to_string()
                    } else {
                        format!("{} ({})", board_edge_type_label(edge.edge_type), edge.label.trim())
                    };
                    out.push_str(&format!(
                        "| {} | {} | {} |\n",
                        src_name.replace('|', "\\|"),
                        rel_label.replace('|', "\\|"),
                        dst_name.replace('|', "\\|")
                    ));
                }
                out.push('\n');
            }
        }
    }

    out
}

/// Exports a custom board (items + maps) as Markdown (with Mermaid flowcharts) or JSON,
/// bundling referenced cover media into safe relative paths with `create_new(true)`.
pub fn export_board_package(
    state: &AppState,
    board: &BoardDetail,
    items: &[BoardItem],
    maps: &[BoardMapDetail],
    format: ExportFormat,
    output_path: Option<&str>,
) -> AppResult<ExportResult> {
    let safe_stem = sanitize_export_stem(&board.summary.name);
    let final_stem = if safe_stem == "origicue-project" {
        format!("board-{}", sanitize_export_stem(&board.summary.id))
    } else {
        safe_stem
    };
    let ext = match format {
        ExportFormat::Markdown => "md",
        ExportFormat::Json => "json",
    };
    let filename = format!("{final_stem}.{ext}");
    let exported_at = Utc::now().to_rfc3339();

    let trimmed_out = output_path.map(str::trim).filter(|s| !s.is_empty());
    let Some(raw_output) = trimmed_out else {
        let empty_map = HashMap::new();
        let content = match format {
            ExportFormat::Markdown => {
                render_board_markdown(board, items, maps, &empty_map, &exported_at)
            }
            ExportFormat::Json => {
                let pkg =
                    build_board_export_package(board, items, maps, &empty_map, &exported_at);
                serde_json::to_string_pretty(&pkg)?
            }
        };
        return Ok(ExportResult {
            format,
            filename,
            written_path: None,
            content,
        });
    };

    let target_path = validate_export_output_path(raw_output)?;
    let media_sources = collect_board_media_paths(items);

    let (main_file_path, media_map) = if is_explicit_export_file(&target_path) {
        reject_if_symlink(&target_path)?;
        if target_path.exists() {
            return Err(AppError::conflict(
                "目标导出文件已存在，为避免覆盖现有数据请更换文件名或选择目录。",
            ));
        }
        let parent = target_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| AppError::validation("导出文件路径缺少有效的父目录。"))?;
        reject_if_symlink(parent)?;
        if !parent.exists() || !parent.is_dir() {
            return Err(AppError::not_found("导出文件的父目录不存在。"));
        }

        let canonical_parent =
            strip_windows_verbatim_prefix(fs::canonicalize(parent).map_err(|err| {
                AppError::storage("无法访问导出文件的父目录。").with_details(err.to_string())
            })?);
        let file_name = target_path
            .file_name()
            .ok_or_else(|| AppError::validation("导出路径缺少有效文件名。"))?;
        let safe_target_file = canonical_parent.join(file_name);
        reject_if_symlink(&safe_target_file)?;

        let file_stem = target_path
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&final_stem);
        let sibling_media_dir = canonical_parent.join(format!("{file_stem}_media"));
        reject_if_symlink(&sibling_media_dir)?;
        let map = copy_referenced_media(state, &sibling_media_dir, &media_sources)?;
        let adjusted_map: HashMap<String, String> = map
            .into_iter()
            .map(|(k, v)| {
                let rel_name = v.strip_prefix("media/").unwrap_or(&v);
                (k, format!("{file_stem}_media/{rel_name}"))
            })
            .collect();
        (safe_target_file, adjusted_map)
    } else {
        let export_folder = create_unique_export_folder(&target_path, &final_stem)?;
        let media_subdir = export_folder.join("media");
        let map = copy_referenced_media(state, &media_subdir, &media_sources)?;
        (export_folder.join(&filename), map)
    };

    let content = match format {
        ExportFormat::Markdown => {
            render_board_markdown(board, items, maps, &media_map, &exported_at)
        }
        ExportFormat::Json => {
            let pkg = build_board_export_package(board, items, maps, &media_map, &exported_at);
            serde_json::to_string_pretty(&pkg)?
        }
    };

    write_new_file_no_overwrite(&main_file_path, content.as_bytes())?;

    let final_filename = main_file_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&filename)
        .to_string();

    Ok(ExportResult {
        format,
        filename: final_filename,
        written_path: Some(main_file_path.to_string_lossy().into_owned()),
        content,
    })
}

/// Decodes a base64 PNG string, strictly verifies the PNG magic header (`\x89PNG\r\n\x1a\n`),
/// enforces the 20 MiB size ceiling, blocks traversal/device prefixes/symlinks, and writes
/// the PNG using `OpenOptions::create_new(true)` (never overwriting existing files).
pub fn save_board_map_png_file(
    png_base64: &str,
    output_path: &str,
) -> AppResult<SaveBoardMapPngResult> {
    let trimmed_b64 = png_base64.trim();
    if trimmed_b64.is_empty() {
        return Err(AppError::validation("导出的 PNG 图片内容不能为空。"));
    }

    let raw_payload = if let Some(rest) = trimmed_b64.strip_prefix("data:image/png;base64,") {
        rest.trim()
    } else if trimmed_b64.starts_with("data:") {
        return Err(AppError::validation("仅支持 image/png 格式的 Base64 图片数据。"));
    } else {
        trimmed_b64
    };

    // Quick pre-decode ceiling check (base64 expands 3 bytes -> 4 chars)
    let max_b64_len = (MAX_BOARD_MAP_PNG_BYTES / 3 + 2) * 4 + 1024;
    if raw_payload.len() > max_b64_len {
        return Err(AppError::validation("导出的 PNG 图片体积超过 20MB 上限。"));
    }

    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw_payload)
        .map_err(|_| AppError::validation("PNG Base64 解码失败，请重试导出。"))?;

    if bytes.is_empty() {
        return Err(AppError::validation("解码后的 PNG 图片内容为空。"));
    }
    if bytes.len() > MAX_BOARD_MAP_PNG_BYTES {
        return Err(AppError::validation("导出的 PNG 图片体积超过 20MB 上限。"));
    }
    if !bytes.starts_with(PNG_MAGIC_BYTES) {
        return Err(AppError::validation(
            "图片数据校验失败：不是合法的 PNG 文件（魔数不匹配）。",
        ));
    }

    let target_path = validate_export_output_path(output_path)?;
    reject_if_symlink(&target_path)?;

    let ext_ok = target_path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if !ext_ok {
        return Err(AppError::validation("导图图片保存路径必须以 .png 结尾。"));
    }

    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| AppError::validation("保存路径缺少有效的父目录。"))?;
    reject_if_symlink(parent)?;
    if !parent.exists() || !parent.is_dir() {
        return Err(AppError::not_found("目标保存目录不存在。"));
    }

    let canonical_parent =
        strip_windows_verbatim_prefix(fs::canonicalize(parent).map_err(|err| {
            AppError::storage("无法访问目标保存目录。").with_details(err.to_string())
        })?);
    let file_name = target_path
        .file_name()
        .ok_or_else(|| AppError::validation("保存路径缺少有效文件名。"))?;
    let safe_target = canonical_parent.join(file_name);
    reject_if_symlink(&safe_target)?;

    write_new_file_no_overwrite(&safe_target, &bytes)?;

    Ok(SaveBoardMapPngResult {
        written_path: safe_target.to_string_lossy().into_owned(),
        size_bytes: bytes.len() as u64,
    })
}
