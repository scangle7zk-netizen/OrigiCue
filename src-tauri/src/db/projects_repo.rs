//! SQLite repository for `projects` CRUD, filtering, and export bundle loading.
//! Owned by `rust-core`.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    CreateProjectPayload, ExportPackagePrompt, ListProjectsQuery, ListPromptsQuery,
    ProjectCategory, ProjectDetail, ProjectLicense, ProjectSummary, ProjectVisibility,
    UpdateProjectPayload,
};
use crate::state::AppState;
use crate::storage::{self, ExportPromptBundle};

use super::{
    escape_like_pattern, new_id, now_rfc3339, parse_project_category, parse_project_license,
    parse_project_visibility, parse_string_vec_json, project_category_to_str,
    project_license_to_str, project_visibility_to_str, prompts_repo, sanitize_tags,
};

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    trimmed.chars().take(64).collect()
}

fn slug_in_use(conn: &Connection, slug: &str, exclude_id: Option<&str>) -> AppResult<bool> {
    let count: i64 = match exclude_id {
        Some(id) => conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE slug = ?1 AND id != ?2",
            params![slug, id],
            |row| row.get(0),
        )?,
        None => conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE slug = ?1",
            params![slug],
            |row| row.get(0),
        )?,
    };
    Ok(count > 0)
}

fn resolve_unique_slug(
    conn: &Connection,
    explicit_slug: Option<&str>,
    project_name: &str,
    exclude_id: Option<&str>,
) -> AppResult<String> {
    if let Some(raw_slug) = explicit_slug.map(str::trim).filter(|s| !s.is_empty()) {
        let cleaned = slugify(raw_slug);
        if cleaned.is_empty() {
            return Err(AppError::validation(
                "项目标识（slug）仅支持英文字母、数字与短横线。",
            ));
        }
        if slug_in_use(conn, &cleaned, exclude_id)? {
            return Err(AppError::conflict("项目标识（slug）已存在，请更换其他标识。"));
        }
        return Ok(cleaned);
    }

    let base = {
        let candidate = slugify(project_name);
        if candidate.is_empty() {
            let short = &Uuid::new_v4().simple().to_string()[..8];
            format!("project-{short}")
        } else {
            candidate
        }
    };

    if !slug_in_use(conn, &base, exclude_id)? {
        return Ok(base);
    }

    for suffix in 2..=30 {
        let candidate = format!("{base}-{suffix}");
        if !slug_in_use(conn, &candidate, exclude_id)? {
            return Ok(candidate);
        }
    }

    let short = &Uuid::new_v4().simple().to_string()[..8];
    Ok(format!("{base}-{short}"))
}

fn validate_optional_cover_path(
    state: &AppState,
    raw: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    // Verify the path strictly stays inside media/ or cache/
    storage::resolve_media_path(state, trimmed)?;
    Ok(Some(trimmed.replace('\\', "/")))
}

fn map_project_summary(state: &AppState, row: &Row<'_>) -> rusqlite::Result<ProjectSummary> {
    let cover_rel: Option<String> = row.get(4)?;
    let cat_raw: String = row.get(5)?;
    let tags_raw: String = row.get(6)?;
    let vis_raw: String = row.get(7)?;
    let open_int: i64 = row.get(8)?;
    let lic_raw: String = row.get(9)?;
    let prompt_count_int: i64 = row.get(10)?;

    let cover_abs = storage::resolve_optional_media_abs_string(state, cover_rel.as_deref());

    Ok(ProjectSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        description: row.get(3)?,
        cover_media_path: cover_rel,
        cover_media_absolute_path: cover_abs,
        category: parse_project_category(&cat_raw),
        tags: parse_string_vec_json(&tags_raw),
        visibility: parse_project_visibility(&vis_raw),
        is_open_source: open_int != 0,
        license: parse_project_license(&lic_raw),
        prompt_count: u32::try_from(prompt_count_int).unwrap_or(0),
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

/// Lists projects with optional keyword, category, visibility, and open-source filters.
pub fn list_projects(
    conn: &Connection,
    state: &AppState,
    query: Option<&ListProjectsQuery>,
) -> AppResult<Vec<ProjectSummary>> {
    let mut sql = String::from(
        "SELECT
            p.id,
            p.name,
            p.slug,
            p.description,
            p.cover_media_path,
            p.category,
            p.tags_json,
            p.visibility,
            p.is_open_source,
            p.license,
            (SELECT COUNT(*) FROM prompts pr WHERE pr.project_id = p.id) AS prompt_count,
            p.created_at,
            p.updated_at
         FROM projects p
         WHERE 1 = 1",
    );
    let mut bind_values: Vec<Value> = Vec::new();

    if let Some(q) = query {
        if let Some(keyword) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let pattern = escape_like_pattern(keyword);
            sql.push_str(
                " AND (
                    p.name LIKE ? ESCAPE '\\' COLLATE NOCASE
                    OR p.slug LIKE ? ESCAPE '\\' COLLATE NOCASE
                    OR p.description LIKE ? ESCAPE '\\' COLLATE NOCASE
                    OR p.tags_json LIKE ? ESCAPE '\\' COLLATE NOCASE
                )",
            );
            for _ in 0..4 {
                bind_values.push(Value::Text(pattern.clone()));
            }
        }

        if let Some(cat) = q
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        {
            sql.push_str(" AND p.category = ?");
            bind_values.push(Value::Text(cat.to_ascii_uppercase()));
        }

        if let Some(vis) = q
            .visibility
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        {
            sql.push_str(" AND p.visibility = ?");
            bind_values.push(Value::Text(vis.to_ascii_uppercase()));
        }

        if q.open_source_only == Some(true) {
            sql.push_str(" AND p.is_open_source = 1");
        }
    }

    sql.push_str(" ORDER BY p.updated_at DESC, p.created_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(bind_values.iter()), |row| {
        map_project_summary(state, row)
    })?;

    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

/// Checks whether a project exists by ID.
pub fn project_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE id = ?1",
        params![id.trim()],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Loads a single project detail (matched by `id` or `slug`) along with its prompt summaries.
pub fn get_project(
    conn: &Connection,
    state: &AppState,
    id_or_slug: &str,
) -> AppResult<ProjectDetail> {
    let key = id_or_slug.trim();
    if key.is_empty() {
        return Err(AppError::validation("项目 ID 或标识不能为空。"));
    }

    let row_opt = conn
        .query_row(
            "SELECT
                p.id,
                p.name,
                p.slug,
                p.description,
                p.cover_media_path,
                p.category,
                p.tags_json,
                p.visibility,
                p.is_open_source,
                p.license,
                (SELECT COUNT(*) FROM prompts pr WHERE pr.project_id = p.id) AS prompt_count,
                p.created_at,
                p.updated_at,
                p.readme
             FROM projects p
             WHERE p.id = ?1 OR p.slug = ?1",
            params![key],
            |row| {
                let summary = map_project_summary(state, row)?;
                let readme: String = row.get(13)?;
                Ok((summary, readme))
            },
        )
        .optional()?;

    let Some((summary, readme)) = row_opt else {
        return Err(AppError::not_found("未找到指定的项目。"));
    };

    let prompts = prompts_repo::list_prompts(
        conn,
        state,
        &ListPromptsQuery {
            project_id: Some(summary.id.clone()),
            q: None,
            modality: None,
        },
    )?;

    Ok(ProjectDetail {
        summary,
        readme,
        prompts,
    })
}

/// Creates a new project with a guaranteed unique slug and returns its full detail.
pub fn create_project(
    conn: &Connection,
    state: &AppState,
    payload: &CreateProjectPayload,
) -> AppResult<ProjectDetail> {
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(AppError::validation("项目名称不能为空且不能超过 120 个字符。"));
    }

    let id = new_id("proj");
    let slug = resolve_unique_slug(conn, payload.slug.as_deref(), name, None)?;
    let description = payload.description.as_deref().unwrap_or("").trim().to_string();
    let readme = payload.readme.as_deref().unwrap_or("").to_string();
    let cover_media_path =
        validate_optional_cover_path(state, payload.cover_media_path.as_deref())?;
    let category = payload.category.unwrap_or(ProjectCategory::General);
    let tags = sanitize_tags(payload.tags.as_deref().unwrap_or(&[]));
    let tags_json = serde_json::to_string(&tags)?;
    let visibility = payload.visibility.unwrap_or(ProjectVisibility::Private);
    let is_open_source = payload.is_open_source.unwrap_or(false);
    let license = payload.license.unwrap_or(ProjectLicense::AllRightsReserved);
    let now = now_rfc3339();

    conn.execute(
        "INSERT INTO projects (
            id, name, slug, description, readme, cover_media_path,
            category, tags_json, visibility, is_open_source, license,
            created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            id,
            name,
            slug,
            description,
            readme,
            cover_media_path,
            project_category_to_str(category),
            tags_json,
            project_visibility_to_str(visibility),
            i64::from(is_open_source),
            project_license_to_str(license),
            now,
            now,
        ],
    )?;

    get_project(conn, state, &id)
}

/// Updates an existing project's metadata, README, cover media, or license.
pub fn update_project(
    conn: &Connection,
    state: &AppState,
    id: &str,
    payload: &UpdateProjectPayload,
) -> AppResult<ProjectDetail> {
    let existing = get_project(conn, state, id)?;
    let project_id = existing.summary.id.clone();

    let name = match payload.name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 120 {
                return Err(AppError::validation("项目名称不能为空且不能超过 120 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.summary.name,
    };

    let slug = match payload.slug.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            resolve_unique_slug(conn, Some(raw), &name, Some(&project_id))?
        }
        _ => existing.summary.slug,
    };

    let description = payload
        .description
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.summary.description);
    let readme = payload.readme.clone().unwrap_or(existing.readme);

    let cover_media_path = match &payload.cover_media_path {
        Some(Some(rel)) => validate_optional_cover_path(state, Some(rel.as_str()))?,
        Some(None) => None,
        None => existing.summary.cover_media_path,
    };

    let category = payload.category.unwrap_or(existing.summary.category);
    let tags = match payload.tags.as_deref() {
        Some(list) => sanitize_tags(list),
        None => existing.summary.tags,
    };
    let tags_json = serde_json::to_string(&tags)?;
    let visibility = payload.visibility.unwrap_or(existing.summary.visibility);
    let is_open_source = payload
        .is_open_source
        .unwrap_or(existing.summary.is_open_source);
    let license = payload.license.unwrap_or(existing.summary.license);
    let now = now_rfc3339();

    conn.execute(
        "UPDATE projects SET
            name = ?2,
            slug = ?3,
            description = ?4,
            readme = ?5,
            cover_media_path = ?6,
            category = ?7,
            tags_json = ?8,
            visibility = ?9,
            is_open_source = ?10,
            license = ?11,
            updated_at = ?12
         WHERE id = ?1",
        params![
            project_id,
            name,
            slug,
            description,
            readme,
            cover_media_path,
            project_category_to_str(category),
            tags_json,
            project_visibility_to_str(visibility),
            i64::from(is_open_source),
            project_license_to_str(license),
            now,
        ],
    )?;

    get_project(conn, state, &project_id)
}

/// Deletes a project (cascades to prompts and versions) and clears `default_project_id` if matched.
pub fn delete_project(conn: &Connection, id: &str) -> AppResult<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("项目 ID 不能为空。"));
    }

    conn.execute_batch("SAVEPOINT origicue_del_project;")?;
    let tx_res = (|| -> AppResult<()> {
        let affected = conn.execute("DELETE FROM projects WHERE id = ?1", params![trimmed])?;
        if affected == 0 {
            return Err(AppError::not_found("未找到指定的项目，可能已被删除。"));
        }
        conn.execute(
            "UPDATE app_settings SET default_project_id = NULL, updated_at = ?2
             WHERE id = 'default' AND default_project_id = ?1",
            params![trimmed, now_rfc3339()],
        )?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_project;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_project; RELEASE SAVEPOINT origicue_del_project;",
            );
            Err(err)
        }
    }
}

/// Touches `updated_at` for an existing project.
pub fn touch_project_updated_at(conn: &Connection, project_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE projects SET updated_at = ?2 WHERE id = ?1",
        params![project_id, now_rfc3339()],
    )?;
    Ok(())
}

/// Loads a project and all of its prompts with complete version histories for Markdown/JSON export.
pub fn load_project_export_bundles(
    conn: &Connection,
    state: &AppState,
    project_id: &str,
) -> AppResult<(ProjectDetail, Vec<ExportPromptBundle>)> {
    let project = get_project(conn, state, project_id)?;
    let mut bundles = Vec::with_capacity(project.prompts.len());

    for summary in &project.prompts {
        let versions = prompts_repo::list_prompt_versions(conn, state, &summary.id)?;
        let latest_version_number = versions.first().map(|v| v.version_number).unwrap_or(0);
        bundles.push(ExportPromptBundle {
            prompt: ExportPackagePrompt {
                id: summary.id.clone(),
                title: summary.title.clone(),
                modality: summary.modality,
                target_model: summary.target_model.clone(),
                tags: summary.tags.clone(),
                source_type: summary.source_type,
                latest_version_number,
                versions,
            },
        });
    }

    Ok((project, bundles))
}
