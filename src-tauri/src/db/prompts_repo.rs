//! SQLite repository for `prompts`, `prompt_versions`, and `media_assets`.
//! Owned by `rust-core`.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::error::{AppError, AppResult};
use crate::models::{
    CreatePromptPayload, CreatePromptVersionPayload, ListPromptsQuery, MediaInfo, MediaKind,
    PromptDetail, PromptModality, PromptParentProject, PromptSourceType, PromptSummary,
    PromptVersion, ReverseStructuredTags, ReverseTargetPresets, RollbackPromptVersionPayload,
    SaveReverseToProjectPayload, UpdatePromptPayload,
};
use crate::state::AppState;
use crate::storage;

use super::{
    escape_like_pattern, media_kind_to_str, new_id, now_rfc3339, parse_media_kind,
    parse_project_category, parse_project_license, parse_project_visibility,
    parse_prompt_modality, parse_prompt_source_type, parse_string_vec_json,
    projects_repo, prompt_modality_to_str, prompt_source_type_to_str, sanitize_tags,
};

fn build_prompt_preview(prompt_zh: &str, prompt_en: &str, system_prompt: &str) -> String {
    let primary = if !prompt_zh.trim().is_empty() {
        prompt_zh
    } else if !prompt_en.trim().is_empty() {
        prompt_en
    } else {
        system_prompt
    };
    let compact = primary.split_whitespace().collect::<Vec<_>>().join(" ");
    const MAX_PREVIEW_CHARS: usize = 160;
    if compact.chars().count() > MAX_PREVIEW_CHARS {
        let truncated: String = compact.chars().take(MAX_PREVIEW_CHARS - 3).collect();
        format!("{truncated}...")
    } else {
        compact
    }
}

fn build_copy_text(prompt_en: &str, prompt_zh: &str, system_prompt: &str) -> String {
    if !prompt_en.trim().is_empty() {
        prompt_en.trim().to_string()
    } else if !prompt_zh.trim().is_empty() {
        prompt_zh.trim().to_string()
    } else {
        system_prompt.trim().to_string()
    }
}

fn validate_optional_media_rel(
    state: &AppState,
    raw: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    storage::resolve_media_path(state, trimmed)?;
    Ok(Some(trimmed.replace('\\', "/")))
}

fn map_prompt_version(state: &AppState, row: &Row<'_>) -> rusqlite::Result<PromptVersion> {
    let version_num: i64 = row.get(2)?;
    let structured_raw: String = row.get(7)?;
    let presets_raw: Option<String> = row.get(8)?;
    let media_rel: Option<String> = row.get(9)?;
    let thumb_rel: Option<String> = row.get(10)?;

    let structured_tags =
        serde_json::from_str::<ReverseStructuredTags>(&structured_raw).unwrap_or_default();
    let target_presets = presets_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<ReverseTargetPresets>(s).ok());
    let media_abs = storage::resolve_optional_media_abs_string(state, media_rel.as_deref());
    let thumb_abs = storage::resolve_optional_media_abs_string(state, thumb_rel.as_deref());

    Ok(PromptVersion {
        id: row.get(0)?,
        prompt_id: row.get(1)?,
        version_number: u32::try_from(version_num).unwrap_or(0),
        prompt_en: row.get(3)?,
        prompt_zh: row.get(4)?,
        negative_prompt: row.get(5)?,
        system_prompt: row.get(6)?,
        structured_tags,
        target_presets,
        media_path: media_rel,
        media_absolute_path: media_abs,
        thumbnail_path: thumb_rel,
        thumbnail_absolute_path: thumb_abs,
        provider_id: row.get(11)?,
        model_used: row.get(12)?,
        changelog: row.get(13)?,
        created_at: row.get(14)?,
    })
}

/// Lists prompt summaries filtered by optional project, modality, and keyword.
pub fn list_prompts(
    conn: &Connection,
    state: &AppState,
    query: &ListPromptsQuery,
) -> AppResult<Vec<PromptSummary>> {
    let mut sql = String::from(
        "SELECT
            p.id,
            p.project_id,
            p.title,
            p.modality,
            p.target_model,
            p.tags_json,
            p.source_type,
            p.created_at,
            p.updated_at,
            (SELECT COUNT(*) FROM prompt_versions pv WHERE pv.prompt_id = p.id) AS version_count,
            COALESCE(lv.version_number, 0) AS latest_version_number,
            lv.media_path,
            lv.thumbnail_path,
            COALESCE(lv.prompt_en, ''),
            COALESCE(lv.prompt_zh, ''),
            COALESCE(lv.system_prompt, '')
         FROM prompts p
         LEFT JOIN prompt_versions lv
           ON lv.prompt_id = p.id
          AND lv.version_number = (
              SELECT MAX(pv2.version_number) FROM prompt_versions pv2 WHERE pv2.prompt_id = p.id
          )
         WHERE 1 = 1",
    );
    let mut bind_values: Vec<Value> = Vec::new();

    if let Some(project_id) = query
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sql.push_str(" AND p.project_id = ?");
        bind_values.push(Value::Text(project_id.to_string()));
    }

    if let Some(modality) = query
        .modality
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
    {
        sql.push_str(" AND p.modality = ?");
        bind_values.push(Value::Text(modality.to_ascii_uppercase()));
    }

    if let Some(keyword) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = escape_like_pattern(keyword);
        sql.push_str(
            " AND (
                p.title LIKE ? ESCAPE '\\' COLLATE NOCASE
                OR p.target_model LIKE ? ESCAPE '\\' COLLATE NOCASE
                OR p.tags_json LIKE ? ESCAPE '\\' COLLATE NOCASE
                OR COALESCE(lv.prompt_en, '') LIKE ? ESCAPE '\\' COLLATE NOCASE
                OR COALESCE(lv.prompt_zh, '') LIKE ? ESCAPE '\\' COLLATE NOCASE
            )",
        );
        for _ in 0..5 {
            bind_values.push(Value::Text(pattern.clone()));
        }
    }

    sql.push_str(" ORDER BY p.updated_at DESC, p.created_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(bind_values.iter()), |row| {
        let modality_raw: String = row.get(3)?;
        let tags_raw: String = row.get(5)?;
        let source_raw: String = row.get(6)?;
        let version_count_int: i64 = row.get(9)?;
        let latest_ver_int: i64 = row.get(10)?;
        let media_rel: Option<String> = row.get(11)?;
        let thumb_rel: Option<String> = row.get(12)?;
        let prompt_en: String = row.get(13)?;
        let prompt_zh: String = row.get(14)?;
        let system_prompt: String = row.get(15)?;

        let media_abs = storage::resolve_optional_media_abs_string(state, media_rel.as_deref());
        let thumb_abs = storage::resolve_optional_media_abs_string(state, thumb_rel.as_deref());

        Ok(PromptSummary {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            modality: parse_prompt_modality(&modality_raw),
            target_model: row.get(4)?,
            tags: parse_string_vec_json(&tags_raw),
            source_type: parse_prompt_source_type(&source_raw),
            version_count: u32::try_from(version_count_int).unwrap_or(0),
            latest_version_number: u32::try_from(latest_ver_int).unwrap_or(0),
            latest_media_path: media_rel,
            latest_media_absolute_path: media_abs,
            latest_thumbnail_path: thumb_rel,
            latest_thumbnail_absolute_path: thumb_abs,
            latest_prompt_preview: build_prompt_preview(&prompt_zh, &prompt_en, &system_prompt),
            latest_copy_text: build_copy_text(&prompt_en, &prompt_zh, &system_prompt),
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
    })?;

    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

/// Lists all versions for a prompt ordered by `version_number DESC`.
pub fn list_prompt_versions(
    conn: &Connection,
    state: &AppState,
    prompt_id: &str,
) -> AppResult<Vec<PromptVersion>> {
    let mut stmt = conn.prepare(
        "SELECT
            id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt,
            system_prompt, structured_tags_json, target_presets_json, media_path,
            thumbnail_path, provider_id, model_used, changelog, created_at
         FROM prompt_versions
         WHERE prompt_id = ?1
         ORDER BY version_number DESC",
    )?;

    let rows = stmt.query_map(params![prompt_id.trim()], |row| {
        map_prompt_version(state, row)
    })?;

    let mut versions = Vec::new();
    for item in rows {
        versions.push(item?);
    }
    Ok(versions)
}

struct PromptRowHeader {
    id: String,
    project_id: String,
    project: PromptParentProject,
    title: String,
    modality: PromptModality,
    target_model: String,
    tags: Vec<String>,
    source_type: PromptSourceType,
    created_at: String,
    updated_at: String,
}

/// Loads full prompt detail including parent project metadata and all versions (descending).
pub fn get_prompt(conn: &Connection, state: &AppState, id: &str) -> AppResult<PromptDetail> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("提示词 ID 不能为空。"));
    }

    let row_opt = conn
        .query_row(
            "SELECT
                p.id,
                p.project_id,
                p.title,
                p.modality,
                p.target_model,
                p.tags_json,
                p.source_type,
                p.created_at,
                p.updated_at,
                proj.name,
                proj.slug,
                proj.category,
                proj.visibility,
                proj.is_open_source,
                proj.license
             FROM prompts p
             INNER JOIN projects proj ON proj.id = p.project_id
             WHERE p.id = ?1",
            params![trimmed],
            |row| {
                let modality_raw: String = row.get(3)?;
                let tags_raw: String = row.get(5)?;
                let source_raw: String = row.get(6)?;
                let proj_cat: String = row.get(11)?;
                let proj_vis: String = row.get(12)?;
                let proj_open: i64 = row.get(13)?;
                let proj_lic: String = row.get(14)?;

                let parent = PromptParentProject {
                    id: row.get(1)?,
                    name: row.get(9)?,
                    slug: row.get(10)?,
                    category: parse_project_category(&proj_cat),
                    visibility: parse_project_visibility(&proj_vis),
                    is_open_source: proj_open != 0,
                    license: parse_project_license(&proj_lic),
                };

                Ok(PromptRowHeader {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    project: parent,
                    title: row.get(2)?,
                    modality: parse_prompt_modality(&modality_raw),
                    target_model: row.get(4)?,
                    tags: parse_string_vec_json(&tags_raw),
                    source_type: parse_prompt_source_type(&source_raw),
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            },
        )
        .optional()?;

    let Some(header) = row_opt else {
        return Err(AppError::not_found("未找到指定的提示词。"));
    };

    let versions = list_prompt_versions(conn, state, &header.id)?;
    let version_count = u32::try_from(versions.len()).unwrap_or(0);
    let latest_version = versions.first().cloned();

    Ok(PromptDetail {
        id: header.id,
        project_id: header.project_id,
        project: header.project,
        title: header.title,
        modality: header.modality,
        target_model: header.target_model,
        tags: header.tags,
        source_type: header.source_type,
        version_count,
        versions,
        latest_version,
        created_at: header.created_at,
        updated_at: header.updated_at,
    })
}

/// Creates a prompt inside an existing project along with its initial `v1` version.
pub fn create_prompt(
    conn: &Connection,
    state: &AppState,
    payload: &CreatePromptPayload,
) -> AppResult<PromptDetail> {
    let project_id = payload.project_id.trim();
    if project_id.is_empty() || !projects_repo::project_exists(conn, project_id)? {
        return Err(AppError::not_found("所属项目不存在，请重新选择目标项目。"));
    }

    let title = payload.title.trim();
    if title.is_empty() || title.chars().count() > 160 {
        return Err(AppError::validation("提示词标题不能为空且不能超过 160 个字符。"));
    }

    let media_path = validate_optional_media_rel(state, payload.media_path.as_deref())?;
    let thumbnail_path = validate_optional_media_rel(state, payload.thumbnail_path.as_deref())?;

    let prompt_id = new_id("prompt");
    let version_id = new_id("pv");
    let modality = payload.modality.unwrap_or(PromptModality::Image);
    let target_model = payload
        .target_model
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let tags = sanitize_tags(payload.tags.as_deref().unwrap_or(&[]));
    let tags_json = serde_json::to_string(&tags)?;
    let source_type = payload.source_type.unwrap_or(PromptSourceType::Manual);

    let prompt_en = payload.prompt_en.as_deref().unwrap_or("").to_string();
    let prompt_zh = payload.prompt_zh.as_deref().unwrap_or("").to_string();
    let negative_prompt = payload.negative_prompt.as_deref().unwrap_or("").to_string();
    let system_prompt = payload.system_prompt.as_deref().unwrap_or("").to_string();
    let structured_tags = payload.structured_tags.clone().unwrap_or_default();
    let structured_tags_json = serde_json::to_string(&structured_tags)?;
    let target_presets_json = payload
        .target_presets
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let changelog = payload
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("初始版本 v1")
        .to_string();
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_create_prompt;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "INSERT INTO prompts (
                id, project_id, title, modality, target_model, tags_json,
                source_type, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                prompt_id,
                project_id,
                title,
                prompt_modality_to_str(modality),
                target_model,
                tags_json,
                prompt_source_type_to_str(source_type),
                now,
                now,
            ],
        )?;

        conn.execute(
            "INSERT INTO prompt_versions (
                id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt,
                system_prompt, structured_tags_json, target_presets_json, media_path,
                thumbnail_path, provider_id, model_used, changelog, created_at
            ) VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                version_id,
                prompt_id,
                prompt_en,
                prompt_zh,
                negative_prompt,
                system_prompt,
                structured_tags_json,
                target_presets_json,
                media_path,
                thumbnail_path,
                payload.provider_id,
                payload.model_used,
                changelog,
                now,
            ],
        )?;

        projects_repo::touch_project_updated_at(conn, project_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_create_prompt;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_create_prompt; RELEASE SAVEPOINT origicue_create_prompt;",
            );
            return Err(err);
        }
    }

    get_prompt(conn, state, &prompt_id)
}

/// Updates prompt metadata (title, modality, target model, tags).
pub fn update_prompt(
    conn: &Connection,
    state: &AppState,
    id: &str,
    payload: &UpdatePromptPayload,
) -> AppResult<PromptDetail> {
    let existing = get_prompt(conn, state, id)?;

    let title = match payload.title.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 160 {
                return Err(AppError::validation("提示词标题不能为空且不能超过 160 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.title,
    };
    let modality = payload.modality.unwrap_or(existing.modality);
    let target_model = payload
        .target_model
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.target_model);
    let tags = match payload.tags.as_deref() {
        Some(list) => sanitize_tags(list),
        None => existing.tags,
    };
    let tags_json = serde_json::to_string(&tags)?;
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_update_prompt;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE prompts SET
                title = ?2,
                modality = ?3,
                target_model = ?4,
                tags_json = ?5,
                updated_at = ?6
             WHERE id = ?1",
            params![
                existing.id,
                title,
                prompt_modality_to_str(modality),
                target_model,
                tags_json,
                now,
            ],
        )?;
        projects_repo::touch_project_updated_at(conn, &existing.project_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_update_prompt;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_update_prompt; RELEASE SAVEPOINT origicue_update_prompt;",
            );
            return Err(err);
        }
    }

    get_prompt(conn, state, &existing.id)
}

/// Deletes a prompt and all of its versions (via foreign key cascade).
pub fn delete_prompt(conn: &Connection, id: &str) -> AppResult<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("提示词 ID 不能为空。"));
    }

    let project_id_opt: Option<String> = conn
        .query_row(
            "SELECT project_id FROM prompts WHERE id = ?1",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()?;

    let Some(project_id) = project_id_opt else {
        return Err(AppError::not_found("未找到指定的提示词，可能已被删除。"));
    };

    conn.execute_batch("SAVEPOINT origicue_del_prompt;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute("DELETE FROM prompts WHERE id = ?1", params![trimmed])?;
        projects_repo::touch_project_updated_at(conn, &project_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_prompt;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_prompt; RELEASE SAVEPOINT origicue_del_prompt;",
            );
            Err(err)
        }
    }
}

/// Appends a new incremented version (`vN + 1`) to an existing prompt.
pub fn create_prompt_version(
    conn: &Connection,
    state: &AppState,
    prompt_id: &str,
    payload: &CreatePromptVersionPayload,
) -> AppResult<PromptDetail> {
    let existing = get_prompt(conn, state, prompt_id)?;
    let latest = existing.latest_version.as_ref();

    let next_version = latest.map(|v| v.version_number + 1).unwrap_or(1);
    let version_id = new_id("pv");

    let prompt_en = payload
        .prompt_en
        .clone()
        .unwrap_or_else(|| latest.map(|v| v.prompt_en.clone()).unwrap_or_default());
    let prompt_zh = payload
        .prompt_zh
        .clone()
        .unwrap_or_else(|| latest.map(|v| v.prompt_zh.clone()).unwrap_or_default());
    let negative_prompt = payload
        .negative_prompt
        .clone()
        .unwrap_or_else(|| latest.map(|v| v.negative_prompt.clone()).unwrap_or_default());
    let system_prompt = payload
        .system_prompt
        .clone()
        .unwrap_or_else(|| latest.map(|v| v.system_prompt.clone()).unwrap_or_default());
    let structured_tags = payload
        .structured_tags
        .clone()
        .unwrap_or_else(|| latest.map(|v| v.structured_tags.clone()).unwrap_or_default());
    let target_presets = payload
        .target_presets
        .clone()
        .or_else(|| latest.and_then(|v| v.target_presets.clone()));

    let media_path = match payload.media_path.as_deref() {
        Some(raw) => validate_optional_media_rel(state, Some(raw))?,
        None => latest.and_then(|v| v.media_path.clone()),
    };
    let thumbnail_path = match payload.thumbnail_path.as_deref() {
        Some(raw) => validate_optional_media_rel(state, Some(raw))?,
        None => latest.and_then(|v| v.thumbnail_path.clone()),
    };
    let provider_id = payload
        .provider_id
        .clone()
        .or_else(|| latest.and_then(|v| v.provider_id.clone()));
    let model_used = payload
        .model_used
        .clone()
        .or_else(|| latest.and_then(|v| v.model_used.clone()));
    let changelog = payload
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("更新版本 v{next_version}"));

    let structured_tags_json = serde_json::to_string(&structured_tags)?;
    let target_presets_json = target_presets
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_add_version;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "INSERT INTO prompt_versions (
                id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt,
                system_prompt, structured_tags_json, target_presets_json, media_path,
                thumbnail_path, provider_id, model_used, changelog, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                version_id,
                existing.id,
                i64::from(next_version),
                prompt_en,
                prompt_zh,
                negative_prompt,
                system_prompt,
                structured_tags_json,
                target_presets_json,
                media_path,
                thumbnail_path,
                provider_id,
                model_used,
                changelog,
                now,
            ],
        )?;
        conn.execute(
            "UPDATE prompts SET updated_at = ?2 WHERE id = ?1",
            params![existing.id, now],
        )?;
        projects_repo::touch_project_updated_at(conn, &existing.project_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_add_version;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_add_version; RELEASE SAVEPOINT origicue_add_version;",
            );
            return Err(err);
        }
    }

    get_prompt(conn, state, &existing.id)
}

/// Rolls back a prompt to `target_version_number` by copying its snapshot into a brand-new
/// incremented version number (history is strictly immutable and never deleted).
pub fn rollback_prompt_version(
    conn: &Connection,
    state: &AppState,
    prompt_id: &str,
    payload: &RollbackPromptVersionPayload,
) -> AppResult<PromptDetail> {
    let existing = get_prompt(conn, state, prompt_id)?;

    let target = existing
        .versions
        .iter()
        .find(|v| v.version_number == payload.target_version_number)
        .ok_or_else(|| {
            AppError::not_found(format!(
                "未找到该提示词的 v{} 版本，无法回滚。",
                payload.target_version_number
            ))
        })?;

    let next_version = existing
        .latest_version
        .as_ref()
        .map(|v| v.version_number + 1)
        .unwrap_or(1);
    let version_id = new_id("pv");
    let changelog = payload
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("回滚至 v{}", payload.target_version_number));

    let structured_tags_json = serde_json::to_string(&target.structured_tags)?;
    let target_presets_json = target
        .target_presets
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_rollback_version;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "INSERT INTO prompt_versions (
                id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt,
                system_prompt, structured_tags_json, target_presets_json, media_path,
                thumbnail_path, provider_id, model_used, changelog, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                version_id,
                existing.id,
                i64::from(next_version),
                target.prompt_en,
                target.prompt_zh,
                target.negative_prompt,
                target.system_prompt,
                structured_tags_json,
                target_presets_json,
                target.media_path,
                target.thumbnail_path,
                target.provider_id,
                target.model_used,
                changelog,
                now,
            ],
        )?;
        conn.execute(
            "UPDATE prompts SET updated_at = ?2 WHERE id = ?1",
            params![existing.id, now],
        )?;
        projects_repo::touch_project_updated_at(conn, &existing.project_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_rollback_version;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_rollback_version; RELEASE SAVEPOINT origicue_rollback_version;",
            );
            return Err(err);
        }
    }

    get_prompt(conn, state, &existing.id)
}

/// Archives a `ReverseResult` into a project: creates a new prompt (`v1`) or appends a new
/// version to an existing `target_prompt_id`.
pub fn save_reverse_to_project(
    conn: &Connection,
    state: &AppState,
    payload: &SaveReverseToProjectPayload,
) -> AppResult<PromptDetail> {
    let project_id = payload.project_id.trim();
    if project_id.is_empty() || !projects_repo::project_exists(conn, project_id)? {
        return Err(AppError::not_found("目标项目不存在，请先创建或选择有效项目。"));
    }

    let rev = &payload.reverse_result;
    let media_path = if rev.media_path.trim().is_empty() {
        None
    } else {
        Some(rev.media_path.clone())
    };
    let thumbnail_path = rev
        .thumbnail_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    if let Some(target_prompt_id) = payload
        .target_prompt_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let target_prompt = get_prompt(conn, state, target_prompt_id)?;
        if target_prompt.project_id != project_id {
            return Err(AppError::validation(
                "所选目标提示词不属于当前项目，请重新选择。",
            ));
        }

        // Update optional metadata overrides on the prompt if explicitly provided
        if payload.title.is_some() || payload.target_model.is_some() || payload.tags.is_some() {
            let _ = update_prompt(
                conn,
                state,
                target_prompt_id,
                &UpdatePromptPayload {
                    title: payload
                        .title
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from),
                    modality: None,
                    target_model: payload
                        .target_model
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from),
                    tags: payload.tags.clone(),
                },
            )?;
        }

        let changelog = payload
            .changelog
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("反推归档（{} / {}）", rev.provider_id, rev.model_used));

        return create_prompt_version(
            conn,
            state,
            target_prompt_id,
            &CreatePromptVersionPayload {
                prompt_en: Some(rev.prompt_en.clone()),
                prompt_zh: Some(rev.prompt_zh.clone()),
                negative_prompt: Some(rev.negative_prompt.clone()),
                system_prompt: None,
                structured_tags: Some(rev.structured_tags.clone()),
                target_presets: Some(rev.target_presets.clone()),
                media_path,
                thumbnail_path,
                provider_id: Some(rev.provider_id.clone()),
                model_used: Some(rev.model_used.clone()),
                changelog: Some(changelog),
            },
        );
    }

    let title = payload
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let t = rev.title.trim();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        })
        .unwrap_or("未命名反推提示词")
        .to_string();

    let modality = match rev.modality {
        MediaKind::Image => PromptModality::Image,
        MediaKind::Video => PromptModality::Video,
    };
    let target_model = payload
        .target_model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| rev.target_model.clone());
    let tags = payload.tags.clone().unwrap_or_else(|| rev.tags.clone());
    let changelog = payload
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("初始反推归档（{} / {}）", rev.provider_id, rev.model_used));

    create_prompt(
        conn,
        state,
        &CreatePromptPayload {
            project_id: project_id.to_string(),
            title,
            modality: Some(modality),
            target_model: Some(target_model),
            tags: Some(tags),
            source_type: Some(rev.source_type),
            prompt_en: Some(rev.prompt_en.clone()),
            prompt_zh: Some(rev.prompt_zh.clone()),
            negative_prompt: Some(rev.negative_prompt.clone()),
            system_prompt: None,
            structured_tags: Some(rev.structured_tags.clone()),
            target_presets: Some(rev.target_presets.clone()),
            media_path,
            thumbnail_path,
            provider_id: Some(rev.provider_id.clone()),
            model_used: Some(rev.model_used.clone()),
            changelog: Some(changelog),
        },
    )
}

// --- Media Assets Repository (shared with `rust-media`) ---

/// Upserts an imported media asset metadata record by `relative_path`, returning the asset ID.
pub fn record_media_asset(conn: &Connection, info: &MediaInfo) -> AppResult<String> {
    let rel = info.relative_path.trim().replace('\\', "/");
    if rel.is_empty() {
        return Err(AppError::validation("媒体相对路径不能为空。"));
    }

    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM media_assets WHERE relative_path = ?1",
            params![rel],
            |row| row.get(0),
        )
        .optional()?;

    let id = existing_id.unwrap_or_else(|| new_id("asset"));
    let now = now_rfc3339();
    let size_i64 = i64::try_from(info.size_bytes).unwrap_or(i64::MAX);

    conn.execute(
        "INSERT INTO media_assets (
            id, media_kind, relative_path, thumbnail_relative_path,
            original_filename, mime_type, size_bytes, width, height,
            duration_sec, ffmpeg_used, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(relative_path) DO UPDATE SET
            media_kind = excluded.media_kind,
            thumbnail_relative_path = excluded.thumbnail_relative_path,
            original_filename = excluded.original_filename,
            mime_type = excluded.mime_type,
            size_bytes = excluded.size_bytes,
            width = excluded.width,
            height = excluded.height,
            duration_sec = excluded.duration_sec,
            ffmpeg_used = excluded.ffmpeg_used",
        params![
            id,
            media_kind_to_str(info.media_kind),
            rel,
            info.thumbnail_relative_path,
            info.original_filename,
            info.mime_type,
            size_i64,
            info.width.map(i64::from),
            info.height.map(i64::from),
            info.duration_sec,
            i64::from(info.ffmpeg_used),
            now,
        ],
    )?;

    Ok(id)
}

/// Looks up a previously indexed media asset record by its relative path.
pub fn get_media_asset_by_path(
    conn: &Connection,
    state: &AppState,
    relative_path: &str,
) -> AppResult<Option<MediaInfo>> {
    let normalized = relative_path.trim().replace('\\', "/");
    if normalized.is_empty() {
        return Ok(None);
    }

    let row_opt = conn
        .query_row(
            "SELECT
                media_kind, relative_path, thumbnail_relative_path,
                original_filename, mime_type, size_bytes, width, height,
                duration_sec, ffmpeg_used
             FROM media_assets
             WHERE relative_path = ?1",
            params![normalized],
            |row| {
                let kind_raw: String = row.get(0)?;
                let rel: String = row.get(1)?;
                let thumb_rel: Option<String> = row.get(2)?;
                let size_i64: i64 = row.get(5)?;
                let width_opt: Option<i64> = row.get(6)?;
                let height_opt: Option<i64> = row.get(7)?;
                let duration_opt: Option<f64> = row.get(8)?;
                let ffmpeg_int: i64 = row.get(9)?;

                let abs = storage::resolve_optional_media_abs_string(state, Some(&rel))
                    .unwrap_or_default();
                let thumb_abs =
                    storage::resolve_optional_media_abs_string(state, thumb_rel.as_deref());

                Ok(MediaInfo {
                    media_kind: parse_media_kind(&kind_raw),
                    relative_path: rel,
                    absolute_path: abs,
                    thumbnail_relative_path: thumb_rel,
                    thumbnail_absolute_path: thumb_abs,
                    original_filename: row.get(3)?,
                    mime_type: row.get(4)?,
                    size_bytes: u64::try_from(size_i64).unwrap_or(0),
                    width: width_opt.and_then(|v| u32::try_from(v).ok()),
                    height: height_opt.and_then(|v| u32::try_from(v).ok()),
                    duration_sec: duration_opt,
                    ffmpeg_used: ffmpeg_int != 0,
                    notice: None,
                })
            },
        )
        .optional()?;

    Ok(row_opt)
}
