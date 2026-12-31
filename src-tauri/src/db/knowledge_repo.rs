//! SQLite repository for Personal Knowledge Base / Inspiration Box V1:
//! items CRUD, FTS5 (`trigram`) + `<3`-char `LIKE` fallback search, batch updates,
//! categories CRUD/reorder, tags rename/merge/delete with FTS5 sync, link metadata,
//! manual AI organize apply/undo snapshots, and bidirectional reverse/project bridging.
//! Owned by `rust-core`.

use std::ffi::OsStr;
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::error::{AppError, AppResult};
use crate::models::{
    BatchUpdateKnowledgePayload, CreateKnowledgeItemPayload, CreatePromptPayload,
    CreatePromptVersionPayload, KnowledgeCaptureSource, KnowledgeCategory, KnowledgeItem,
    KnowledgeItemKind, KnowledgeItemStatus, KnowledgeListResult, KnowledgeMediaItem,
    KnowledgeQuery, KnowledgeSortBy, KnowledgeTag, LinkMetadata, MediaKind, OrganizeResult,
    PreOrganizeSnapshot, PromptDetail, PromptModality, PromptSourceType,
    SaveKnowledgeToProjectPayload, SaveReverseToKnowledgePayload, UpdateKnowledgeItemPayload,
    UpsertKnowledgeCategoryPayload,
};
use crate::state::AppState;
use crate::storage;

use super::{
    escape_like_pattern, knowledge_capture_source_to_str, knowledge_kind_to_str,
    knowledge_status_to_str, media_kind_to_str, new_id, now_rfc3339,
    parse_knowledge_capture_source, parse_knowledge_kind, parse_knowledge_status,
    parse_media_kind, projects_repo, prompts_repo, sanitize_tags,
};

const DEFAULT_LIST_LIMIT: u32 = 100;
const MAX_LIST_LIMIT: u32 = 10_000;
const FALLBACK_CATEGORY_NAME: &str = "随想待办";

struct KnowledgeItemRow {
    id: String,
    kind: KnowledgeItemKind,
    title: String,
    content: String,
    summary: String,
    source_url: Option<String>,
    source_domain: Option<String>,
    link_metadata: Option<LinkMetadata>,
    status: KnowledgeItemStatus,
    category_id: Option<String>,
    category_name: Option<String>,
    captured_via: KnowledgeCaptureSource,
    pinned: bool,
    favorite: bool,
    organized_by: Option<String>,
    organized_at: Option<String>,
    pre_organize_snapshot: Option<PreOrganizeSnapshot>,
    source_project_prompt_id: Option<String>,
    created_at: String,
    updated_at: String,
}

fn extract_domain_from_url(raw: Option<&str>) -> Option<String> {
    let url = raw?.trim();
    if url.is_empty() {
        return None;
    }
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?.trim();
    if host.is_empty() {
        return None;
    }
    Some(host.trim_start_matches("www.").to_ascii_lowercase())
}

fn validate_optional_http_url(raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::validation("来源链接格式无效，不能包含空格或控制字符。"));
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(AppError::validation("来源链接仅支持 http:// 或 https:// 协议。"));
    }
    Ok(Some(trimmed.to_string()))
}

fn sanitize_link_metadata_for_db(meta: &LinkMetadata) -> LinkMetadata {
    let mut cleaned = meta.clone();
    // Never persist local absolute paths into SQLite
    cleaned.image_absolute_path = None;
    cleaned
}

fn hydrate_link_metadata(state: &AppState, raw_json: Option<&str>) -> Option<LinkMetadata> {
    let json = raw_json?;
    let mut meta = serde_json::from_str::<LinkMetadata>(json).ok()?;
    meta.image_absolute_path =
        storage::resolve_optional_media_abs_string(state, meta.image_media_path.as_deref());
    Some(meta)
}

fn infer_media_kind_from_path(rel_path: &str) -> MediaKind {
    let ext = Path::new(rel_path)
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("mp4" | "mov" | "webm") => MediaKind::Video,
        _ => MediaKind::Image,
    }
}

fn validate_media_paths(
    state: &AppState,
    paths: &[String],
) -> AppResult<Vec<(String, MediaKind)>> {
    let mut validated = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        storage::resolve_media_path(state, trimmed)?;
        let normalized = trimmed.replace('\\', "/");
        if !validated
            .iter()
            .any(|(existing, _): &(String, MediaKind)| existing == &normalized)
        {
            let kind = infer_media_kind_from_path(&normalized);
            validated.push((normalized, kind));
        }
    }
    Ok(validated)
}

fn category_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM knowledge_categories WHERE id = ?1",
        params![id.trim()],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn validate_optional_category_id(
    conn: &Connection,
    raw: Option<&str>,
) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if !category_exists(conn, trimmed)? {
        return Err(AppError::not_found("指定的知识分类不存在。"));
    }
    Ok(Some(trimmed.to_string()))
}

fn ensure_tag_id(conn: &Connection, tag_name: &str) -> AppResult<String> {
    let trimmed = tag_name.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("标签名称不能为空。"));
    }

    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM knowledge_tags WHERE name = ?1 COLLATE NOCASE",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(id) = existing {
        return Ok(id);
    }

    let id = new_id("ktag");
    let now = now_rfc3339();
    conn.execute(
        "INSERT INTO knowledge_tags (id, name, created_at) VALUES (?1, ?2, ?3)",
        params![id, trimmed, now],
    )?;
    Ok(id)
}

fn refresh_item_tags_text(conn: &Connection, item_id: &str) -> AppResult<()> {
    let mut stmt = conn.prepare(
        "SELECT kt.name
         FROM knowledge_tags kt
         INNER JOIN knowledge_item_tags kit ON kit.tag_id = kt.id
         WHERE kit.item_id = ?1
         ORDER BY kt.name COLLATE NOCASE ASC",
    )?;
    let names_iter = stmt.query_map(params![item_id], |row| row.get::<_, String>(0))?;
    let mut names = Vec::new();
    for item in names_iter {
        names.push(item?);
    }
    let tags_text = names.join(" ");
    conn.execute(
        "UPDATE knowledge_items SET tags_text = ?2 WHERE id = ?1",
        params![item_id, tags_text],
    )?;
    Ok(())
}

fn replace_item_tags(conn: &Connection, item_id: &str, raw_tags: &[String]) -> AppResult<()> {
    let clean_tags = sanitize_tags(raw_tags);
    conn.execute(
        "DELETE FROM knowledge_item_tags WHERE item_id = ?1",
        params![item_id],
    )?;
    for name in &clean_tags {
        let tag_id = ensure_tag_id(conn, name)?;
        conn.execute(
            "INSERT OR IGNORE INTO knowledge_item_tags (item_id, tag_id) VALUES (?1, ?2)",
            params![item_id, tag_id],
        )?;
    }
    refresh_item_tags_text(conn, item_id)
}

fn replace_item_media(
    conn: &Connection,
    item_id: &str,
    media_entries: &[(String, MediaKind)],
) -> AppResult<()> {
    conn.execute(
        "DELETE FROM knowledge_media WHERE item_id = ?1",
        params![item_id],
    )?;
    let now = now_rfc3339();
    for (idx, (rel_path, kind)) in media_entries.iter().enumerate() {
        let id = new_id("kmed");
        let sort_order = i32::try_from(idx).unwrap_or(i32::MAX);
        conn.execute(
            "INSERT INTO knowledge_media (id, item_id, media_path, media_type, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                item_id,
                rel_path,
                media_kind_to_str(*kind),
                sort_order,
                now
            ],
        )?;
    }
    Ok(())
}

fn load_item_tags(conn: &Connection, item_id: &str) -> AppResult<Vec<KnowledgeTag>> {
    let mut stmt = conn.prepare(
        "SELECT
            kt.id,
            kt.name,
            (SELECT COUNT(*) FROM knowledge_item_tags kit2 WHERE kit2.tag_id = kt.id) AS item_count
         FROM knowledge_tags kt
         INNER JOIN knowledge_item_tags kit ON kit.tag_id = kt.id
         WHERE kit.item_id = ?1
         ORDER BY kt.name COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map(params![item_id], |row| {
        let count_i64: i64 = row.get(2)?;
        Ok(KnowledgeTag {
            id: row.get(0)?,
            name: row.get(1)?,
            item_count: u32::try_from(count_i64).unwrap_or(0),
        })
    })?;
    let mut tags = Vec::new();
    for item in rows {
        tags.push(item?);
    }
    Ok(tags)
}

fn load_item_media(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
) -> AppResult<Vec<KnowledgeMediaItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, media_path, media_type, sort_order, created_at
         FROM knowledge_media
         WHERE item_id = ?1
         ORDER BY sort_order ASC, created_at ASC",
    )?;
    let rows = stmt.query_map(params![item_id], |row| {
        let rel_path: String = row.get(1)?;
        let media_type_raw: String = row.get(2)?;
        let sort_i64: i64 = row.get(3)?;
        let abs = storage::resolve_optional_media_abs_string(state, Some(&rel_path))
            .unwrap_or_default();
        Ok(KnowledgeMediaItem {
            id: row.get(0)?,
            media_path: rel_path,
            absolute_path: abs,
            media_type: parse_media_kind(&media_type_raw),
            sort_order: i32::try_from(sort_i64).unwrap_or(0),
            created_at: row.get(4)?,
        })
    })?;
    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

fn map_item_row(state: &AppState, row: &Row<'_>) -> rusqlite::Result<KnowledgeItemRow> {
    let kind_raw: String = row.get(1)?;
    let source_url: Option<String> = row.get(5)?;
    let source_domain_raw: Option<String> = row.get(6)?;
    let link_meta_raw: Option<String> = row.get(7)?;
    let status_raw: String = row.get(8)?;
    let captured_raw: String = row.get(11)?;
    let pinned_int: i64 = row.get(12)?;
    let favorite_int: i64 = row.get(13)?;
    let organized_by: Option<String> = row.get(14)?;
    let organized_at: Option<String> = row.get(15)?;
    let snapshot_raw: Option<String> = row.get(16)?;

    let link_metadata = hydrate_link_metadata(state, link_meta_raw.as_deref());
    let pre_organize_snapshot = snapshot_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<PreOrganizeSnapshot>(s).ok());
    let source_domain = source_domain_raw
        .filter(|s| !s.trim().is_empty())
        .or_else(|| extract_domain_from_url(source_url.as_deref()));

    Ok(KnowledgeItemRow {
        id: row.get(0)?,
        kind: parse_knowledge_kind(&kind_raw),
        title: row.get(2)?,
        content: row.get(3)?,
        summary: row.get(4)?,
        source_url,
        source_domain,
        link_metadata,
        status: parse_knowledge_status(&status_raw),
        category_id: row.get(9)?,
        category_name: row.get(10)?,
        captured_via: parse_knowledge_capture_source(&captured_raw),
        pinned: pinned_int != 0,
        favorite: favorite_int != 0,
        organized_by,
        organized_at,
        pre_organize_snapshot,
        source_project_prompt_id: row.get(17)?,
        created_at: row.get(18)?,
        updated_at: row.get(19)?,
    })
}

fn hydrate_item(
    conn: &Connection,
    state: &AppState,
    raw: KnowledgeItemRow,
) -> AppResult<KnowledgeItem> {
    let tags = load_item_tags(conn, &raw.id)?;
    let media = load_item_media(conn, state, &raw.id)?;
    let has_undo_snapshot = raw.pre_organize_snapshot.is_some();

    Ok(KnowledgeItem {
        id: raw.id,
        kind: raw.kind,
        title: raw.title,
        content: raw.content,
        summary: raw.summary,
        source_url: raw.source_url,
        source_domain: raw.source_domain,
        link_metadata: raw.link_metadata,
        status: raw.status,
        category_id: raw.category_id,
        category_name: raw.category_name,
        tags,
        media,
        captured_via: raw.captured_via,
        pinned: raw.pinned,
        favorite: raw.favorite,
        organized_by: raw.organized_by,
        organized_at: raw.organized_at,
        pre_organize_snapshot: raw.pre_organize_snapshot,
        has_undo_snapshot,
        source_project_prompt_id: raw.source_project_prompt_id,
        created_at: raw.created_at,
        updated_at: raw.updated_at,
    })
}

/// Builds WHERE predicates for `KnowledgeQuery`, using FTS5 `trigram` when every search token
/// has `>= 3` Unicode characters and falling back to safe escaped `LIKE` for `< 3`-char tokens.
fn build_knowledge_where_clause(query: &KnowledgeQuery) -> (String, Vec<Value>) {
    let mut where_sql = String::from(" WHERE 1 = 1");
    let mut binds: Vec<Value> = Vec::new();

    if let Some(kind) = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
    {
        where_sql.push_str(" AND ki.kind = ?");
        binds.push(Value::Text(kind.to_ascii_lowercase()));
    }

    if let Some(status) = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
    {
        where_sql.push_str(" AND ki.status = ?");
        binds.push(Value::Text(status.to_ascii_lowercase()));
    }

    if let Some(cat_id) = query
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
    {
        if cat_id.eq_ignore_ascii_case("uncat")
            || cat_id.eq_ignore_ascii_case("uncategorized")
            || cat_id.eq_ignore_ascii_case("__uncategorized__")
            || cat_id.eq_ignore_ascii_case("none")
        {
            where_sql.push_str(" AND ki.category_id IS NULL");
        } else {
            where_sql.push_str(" AND ki.category_id = ?");
            binds.push(Value::Text(cat_id.to_string()));
        }
    }

    if let Some(tag_ids) = query.tag_ids.as_ref() {
        for raw_tag_id in tag_ids {
            let trimmed = raw_tag_id.trim();
            if trimmed.is_empty() {
                continue;
            }
            where_sql.push_str(
                " AND EXISTS (
                    SELECT 1 FROM knowledge_item_tags kit
                    WHERE kit.item_id = ki.id AND kit.tag_id = ?
                )",
            );
            binds.push(Value::Text(trimmed.to_string()));
        }
    }

    if let Some(pinned) = query.pinned {
        where_sql.push_str(" AND ki.pinned = ?");
        binds.push(Value::Integer(i64::from(pinned)));
    }

    if let Some(favorite) = query.favorite {
        where_sql.push_str(" AND ki.favorite = ?");
        binds.push(Value::Integer(i64::from(favorite)));
    }

    if let Some(date_from) = query
        .date_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        where_sql.push_str(" AND ki.created_at >= ?");
        binds.push(Value::Text(date_from.to_string()));
    }

    if let Some(date_to) = query
        .date_to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if date_to.len() == 10 && !date_to.contains('T') {
            where_sql.push_str(" AND substr(ki.created_at, 1, 10) <= ?");
        } else {
            where_sql.push_str(" AND ki.created_at <= ?");
        }
        binds.push(Value::Text(date_to.to_string()));
    }

    if let Some(raw_search) = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let tokens: Vec<&str> = raw_search.split_whitespace().collect();
        if !tokens.is_empty() {
            let can_use_fts5 = tokens.iter().all(|tok| tok.chars().count() >= 3);
            if can_use_fts5 {
                let fts_query = tokens
                    .iter()
                    .map(|tok| format!("\"{}\"", tok.replace('"', "\"\"")))
                    .collect::<Vec<_>>()
                    .join(" ");
                where_sql.push_str(
                    " AND ki.rowid IN (
                        SELECT rowid FROM knowledge_items_fts WHERE knowledge_items_fts MATCH ?
                    )",
                );
                binds.push(Value::Text(fts_query));
            } else {
                for tok in tokens {
                    let pattern = escape_like_pattern(tok);
                    where_sql.push_str(
                        " AND (
                            ki.title LIKE ? ESCAPE '\\' COLLATE NOCASE
                            OR ki.content LIKE ? ESCAPE '\\' COLLATE NOCASE
                            OR ki.summary LIKE ? ESCAPE '\\' COLLATE NOCASE
                            OR COALESCE(ki.source_url, '') LIKE ? ESCAPE '\\' COLLATE NOCASE
                            OR ki.tags_text LIKE ? ESCAPE '\\' COLLATE NOCASE
                        )",
                    );
                    for _ in 0..5 {
                        binds.push(Value::Text(pattern.clone()));
                    }
                }
            }
        }
    }

    (where_sql, binds)
}

/// Lists knowledge items matching multi-dimensional filters and FTS5/LIKE search,
/// along with filtered total and global status counts.
pub fn list_knowledge_items(
    conn: &Connection,
    state: &AppState,
    query: &KnowledgeQuery,
) -> AppResult<KnowledgeListResult> {
    let (where_sql, binds) = build_knowledge_where_clause(query);

    let count_sql = format!("SELECT COUNT(*) FROM knowledge_items ki{where_sql}");
    let total_i64: i64 = conn.query_row(
        &count_sql,
        params_from_iter(binds.iter()),
        |row| row.get(0),
    )?;

    let order_clause = match query.sort.unwrap_or_default() {
        KnowledgeSortBy::PinnedUpdatedDesc => {
            " ORDER BY ki.pinned DESC, ki.updated_at DESC, ki.created_at DESC"
        }
        KnowledgeSortBy::UpdatedDesc => " ORDER BY ki.updated_at DESC, ki.created_at DESC",
        KnowledgeSortBy::CreatedDesc => " ORDER BY ki.created_at DESC",
        KnowledgeSortBy::CreatedAsc => " ORDER BY ki.created_at ASC",
        KnowledgeSortBy::TitleAsc => " ORDER BY ki.title COLLATE NOCASE ASC, ki.updated_at DESC",
    };

    let limit = query
        .limit
        .unwrap_or(DEFAULT_LIST_LIMIT)
        .clamp(1, MAX_LIST_LIMIT);
    let offset = query.offset.unwrap_or(0);

    let select_sql = format!(
        "SELECT
            ki.id,
            ki.kind,
            ki.title,
            ki.content,
            ki.summary,
            ki.source_url,
            ki.source_domain,
            ki.link_metadata_json,
            ki.status,
            ki.category_id,
            kc.name AS category_name,
            ki.captured_via,
            ki.pinned,
            ki.favorite,
            ki.organized_by,
            ki.organized_at,
            ki.pre_organize_snapshot_json,
            ki.source_project_prompt_id,
            ki.created_at,
            ki.updated_at
         FROM knowledge_items ki
         LEFT JOIN knowledge_categories kc ON kc.id = ki.category_id{where_sql}{order_clause}
         LIMIT ? OFFSET ?"
    );

    let mut select_binds = binds;
    select_binds.push(Value::Integer(i64::from(limit)));
    select_binds.push(Value::Integer(i64::from(offset)));

    let mut stmt = conn.prepare(&select_sql)?;
    let rows = stmt.query_map(params_from_iter(select_binds.iter()), |row| {
        map_item_row(state, row)
    })?;

    let mut raw_items = Vec::new();
    for item in rows {
        raw_items.push(item?);
    }

    let mut items = Vec::with_capacity(raw_items.len());
    for raw in raw_items {
        items.push(hydrate_item(conn, state, raw)?);
    }

    let (inbox_count, organized_count, archived_count, uncategorized_count, total_all) = conn
        .query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN status = 'inbox' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'organized' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'archived' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN category_id IS NULL THEN 1 ELSE 0 END), 0),
                COUNT(*)
             FROM knowledge_items",
            [],
            |row| {
                let inbox: i64 = row.get(0)?;
                let org: i64 = row.get(1)?;
                let arch: i64 = row.get(2)?;
                let uncat: i64 = row.get(3)?;
                let all: i64 = row.get(4)?;
                Ok((
                    u32::try_from(inbox).unwrap_or(0),
                    u32::try_from(org).unwrap_or(0),
                    u32::try_from(arch).unwrap_or(0),
                    u32::try_from(uncat).unwrap_or(0),
                    u32::try_from(all).unwrap_or(0),
                ))
            },
        )?;

    Ok(KnowledgeListResult {
        items,
        total: u32::try_from(total_i64).unwrap_or(0),
        inbox_count,
        organized_count,
        archived_count,
        uncategorized_count,
        total_all,
    })
}

/// Loads a single `KnowledgeItem` with its tags, media attachments, link metadata, and undo snapshot.
pub fn get_knowledge_item(
    conn: &Connection,
    state: &AppState,
    id: &str,
) -> AppResult<KnowledgeItem> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("知识库条目 ID 不能为空。"));
    }

    let row_opt = conn
        .query_row(
            "SELECT
                ki.id,
                ki.kind,
                ki.title,
                ki.content,
                ki.summary,
                ki.source_url,
                ki.source_domain,
                ki.link_metadata_json,
                ki.status,
                ki.category_id,
                kc.name AS category_name,
                ki.captured_via,
                ki.pinned,
                ki.favorite,
                ki.organized_by,
                ki.organized_at,
                ki.pre_organize_snapshot_json,
                ki.source_project_prompt_id,
                ki.created_at,
                ki.updated_at
             FROM knowledge_items ki
             LEFT JOIN knowledge_categories kc ON kc.id = ki.category_id
             WHERE ki.id = ?1",
            params![trimmed],
            |row| map_item_row(state, row),
        )
        .optional()?;

    let Some(raw) = row_opt else {
        return Err(AppError::not_found("未找到指定的知识库条目。"));
    };

    hydrate_item(conn, state, raw)
}

fn infer_item_kind(
    explicit: Option<KnowledgeItemKind>,
    source_url: Option<&str>,
    content: &str,
    media: &[(String, MediaKind)],
) -> KnowledgeItemKind {
    if let Some(kind) = explicit {
        return kind;
    }
    if !media.is_empty() {
        if !content.trim().is_empty() || source_url.is_some() {
            return KnowledgeItemKind::Mixed;
        }
        if media.iter().all(|(_, k)| *k == MediaKind::Video) {
            return KnowledgeItemKind::Video;
        }
        return KnowledgeItemKind::Image;
    }
    if source_url.is_some() {
        return KnowledgeItemKind::Link;
    }
    KnowledgeItemKind::Note
}

/// Creates a new knowledge item with validated URL, category, tags, and media attachments.
pub fn create_knowledge_item(
    conn: &Connection,
    state: &AppState,
    payload: &CreateKnowledgeItemPayload,
) -> AppResult<KnowledgeItem> {
    let title = payload.title.as_deref().unwrap_or("").trim().to_string();
    let content = payload.content.as_deref().unwrap_or("").to_string();
    let summary = payload.summary.as_deref().unwrap_or("").trim().to_string();
    let source_url = validate_optional_http_url(payload.source_url.as_deref())?;
    let source_domain = extract_domain_from_url(source_url.as_deref());
    let category_id = validate_optional_category_id(conn, payload.category_id.as_deref())?;
    let media_entries = validate_media_paths(state, payload.media_paths.as_deref().unwrap_or(&[]))?;

    if title.is_empty()
        && content.trim().is_empty()
        && source_url.is_none()
        && media_entries.is_empty()
    {
        return Err(AppError::validation(
            "灵感内容不能为空，请输入文本、链接或附带图片/视频。",
        ));
    }

    if title.chars().count() > 200 {
        return Err(AppError::validation("标题长度不能超过 200 个字符。"));
    }

    let kind = infer_item_kind(payload.kind, source_url.as_deref(), &content, &media_entries);
    let status = payload.status.unwrap_or(KnowledgeItemStatus::Inbox);
    let captured_via = payload.captured_via.unwrap_or(KnowledgeCaptureSource::MainBar);
    let pinned = payload.pinned.unwrap_or(false);
    let favorite = payload.favorite.unwrap_or(false);
    let link_metadata_json = payload
        .link_metadata
        .as_ref()
        .map(|m| serde_json::to_string(&sanitize_link_metadata_for_db(m)))
        .transpose()?;

    let id = new_id("ki");
    let now = now_rfc3339();
    let clean_tags = sanitize_tags(payload.tags.as_deref().unwrap_or(&[]));

    conn.execute_batch("SAVEPOINT origicue_create_ki;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "INSERT INTO knowledge_items (
                id, kind, title, content, summary, source_url, source_domain, link_metadata_json,
                status, category_id, captured_via, pinned, favorite, tags_text,
                organized_by, organized_at, pre_organize_snapshot_json,
                source_project_prompt_id, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '', NULL, NULL, NULL, ?14, ?15, ?16)",
            params![
                id,
                knowledge_kind_to_str(kind),
                title,
                content,
                summary,
                source_url,
                source_domain,
                link_metadata_json,
                knowledge_status_to_str(status),
                category_id,
                knowledge_capture_source_to_str(captured_via),
                i64::from(pinned),
                i64::from(favorite),
                payload.source_project_prompt_id,
                now,
                now,
            ],
        )?;

        if !clean_tags.is_empty() {
            replace_item_tags(conn, &id, &clean_tags)?;
        }
        if !media_entries.is_empty() {
            replace_item_media(conn, &id, &media_entries)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_create_ki;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_create_ki; RELEASE SAVEPOINT origicue_create_ki;",
            );
            return Err(err);
        }
    }

    get_knowledge_item(conn, state, &id)
}

/// Updates an existing knowledge item (preserving tri-state `Option<Option<T>>` fields).
pub fn update_knowledge_item(
    conn: &Connection,
    state: &AppState,
    id: &str,
    payload: &UpdateKnowledgeItemPayload,
) -> AppResult<KnowledgeItem> {
    let existing = get_knowledge_item(conn, state, id)?;

    let kind = payload.kind.unwrap_or(existing.kind);
    let title = match payload.title.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.chars().count() > 200 {
                return Err(AppError::validation("标题长度不能超过 200 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.title,
    };
    let content = payload.content.clone().unwrap_or(existing.content);
    let summary = payload
        .summary
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.summary);

    let source_url = match &payload.source_url {
        Some(Some(url)) => validate_optional_http_url(Some(url.as_str()))?,
        Some(None) => None,
        None => existing.source_url,
    };
    let source_domain = extract_domain_from_url(source_url.as_deref());

    let link_metadata = match &payload.link_metadata {
        Some(Some(meta)) => Some(sanitize_link_metadata_for_db(meta)),
        Some(None) => None,
        None => existing
            .link_metadata
            .as_ref()
            .map(sanitize_link_metadata_for_db),
    };
    let link_metadata_json = link_metadata
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;

    let status = payload.status.unwrap_or(existing.status);
    let category_id = match &payload.category_id {
        Some(Some(cid)) => validate_optional_category_id(conn, Some(cid.as_str()))?,
        Some(None) => None,
        None => existing.category_id,
    };

    let pinned = payload.pinned.unwrap_or(existing.pinned);
    let favorite = payload.favorite.unwrap_or(existing.favorite);
    let media_entries_opt = payload
        .media_paths
        .as_deref()
        .map(|paths| validate_media_paths(state, paths))
        .transpose()?;
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_update_ki;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE knowledge_items SET
                kind = ?2,
                title = ?3,
                content = ?4,
                summary = ?5,
                source_url = ?6,
                source_domain = ?7,
                link_metadata_json = ?8,
                status = ?9,
                category_id = ?10,
                pinned = ?11,
                favorite = ?12,
                updated_at = ?13
             WHERE id = ?1",
            params![
                existing.id,
                knowledge_kind_to_str(kind),
                title,
                content,
                summary,
                source_url,
                source_domain,
                link_metadata_json,
                knowledge_status_to_str(status),
                category_id,
                i64::from(pinned),
                i64::from(favorite),
                now,
            ],
        )?;

        if let Some(ref tags) = payload.tags {
            replace_item_tags(conn, &existing.id, tags)?;
        }
        if let Some(ref entries) = media_entries_opt {
            replace_item_media(conn, &existing.id, entries)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_update_ki;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_update_ki; RELEASE SAVEPOINT origicue_update_ki;",
            );
            return Err(err);
        }
    }

    get_knowledge_item(conn, state, &existing.id)
}

/// Deletes a single knowledge item (cascades media/tags, FTS5 delete trigger, and cleans up
/// stale references in `custom_board_items.linked_knowledge_ids_json` without deleting board items).
pub fn delete_knowledge_item(conn: &Connection, id: &str) -> AppResult<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("知识库条目 ID 不能为空。"));
    }

    conn.execute_batch("SAVEPOINT origicue_del_ki;")?;
    let tx_res = (|| -> AppResult<()> {
        let affected =
            conn.execute("DELETE FROM knowledge_items WHERE id = ?1", params![trimmed])?;
        if affected == 0 {
            return Err(AppError::not_found("未找到指定的知识库条目，可能已被删除。"));
        }
        super::boards_repo::unlink_deleted_knowledge_ids(conn, &[trimmed.to_string()])?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_ki;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_ki; RELEASE SAVEPOINT origicue_del_ki;",
            );
            Err(err)
        }
    }
}

/// Applies batch status/category/tag mutations or batch deletion to selected knowledge items.
pub fn batch_update_knowledge_items(
    conn: &Connection,
    payload: &BatchUpdateKnowledgePayload,
) -> AppResult<u32> {
    let ids: Vec<String> = payload
        .item_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if ids.is_empty() {
        return Err(AppError::validation("请至少选择一条知识库条目。"));
    }

    if let Some(Some(ref cid)) = payload.category_id {
        if !cid.trim().is_empty() && !category_exists(conn, cid)? {
            return Err(AppError::not_found("指定的目标知识分类不存在。"));
        }
    }

    let now = now_rfc3339();
    let add_tags = sanitize_tags(payload.add_tags.as_deref().unwrap_or(&[]));
    let remove_tags: Vec<String> = payload
        .remove_tags
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();

    conn.execute_batch("SAVEPOINT origicue_batch_ki;")?;
    let tx_res = (|| -> AppResult<u32> {
        let mut affected_count: u32 = 0;

        if payload.delete == Some(true) {
            let mut deleted_ids = Vec::new();
            for item_id in &ids {
                let deleted = conn.execute(
                    "DELETE FROM knowledge_items WHERE id = ?1",
                    params![item_id],
                )?;
                if deleted > 0 {
                    affected_count += 1;
                    deleted_ids.push(item_id.clone());
                }
            }
            super::boards_repo::unlink_deleted_knowledge_ids(conn, &deleted_ids)?;
            return Ok(affected_count);
        }

        let add_tag_ids: Vec<String> = add_tags
            .iter()
            .map(|name| ensure_tag_id(conn, name))
            .collect::<AppResult<Vec<_>>>()?;

        for item_id in &ids {
            let exists: i64 = conn.query_row(
                "SELECT COUNT(*) FROM knowledge_items WHERE id = ?1",
                params![item_id],
                |row| row.get(0),
            )?;
            if exists == 0 {
                continue;
            }

            if let Some(status) = payload.status {
                conn.execute(
                    "UPDATE knowledge_items SET status = ?2, updated_at = ?3 WHERE id = ?1",
                    params![item_id, knowledge_status_to_str(status), now],
                )?;
            }

            match &payload.category_id {
                Some(Some(cid)) if !cid.trim().is_empty() => {
                    conn.execute(
                        "UPDATE knowledge_items SET category_id = ?2, updated_at = ?3 WHERE id = ?1",
                        params![item_id, cid.trim(), now],
                    )?;
                }
                Some(_) => {
                    conn.execute(
                        "UPDATE knowledge_items SET category_id = NULL, updated_at = ?2 WHERE id = ?1",
                        params![item_id, now],
                    )?;
                }
                None => {}
            }

            let mut tags_mutated = false;
            for tag_id in &add_tag_ids {
                conn.execute(
                    "INSERT OR IGNORE INTO knowledge_item_tags (item_id, tag_id) VALUES (?1, ?2)",
                    params![item_id, tag_id],
                )?;
                tags_mutated = true;
            }

            for rm in &remove_tags {
                let removed = conn.execute(
                    "DELETE FROM knowledge_item_tags
                     WHERE item_id = ?1
                       AND tag_id IN (
                           SELECT id FROM knowledge_tags
                           WHERE id = ?2 OR name = ?2 COLLATE NOCASE
                       )",
                    params![item_id, rm],
                )?;
                if removed > 0 {
                    tags_mutated = true;
                }
            }

            if tags_mutated {
                refresh_item_tags_text(conn, item_id)?;
                conn.execute(
                    "UPDATE knowledge_items SET updated_at = ?2 WHERE id = ?1",
                    params![item_id, now],
                )?;
            }

            affected_count += 1;
        }

        Ok(affected_count)
    })();

    match tx_res {
        Ok(count) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_batch_ki;")?;
            Ok(count)
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_batch_ki; RELEASE SAVEPOINT origicue_batch_ki;",
            );
            Err(err)
        }
    }
}

// --- Categories Repository ---

/// Lists all knowledge categories ordered by `sort ASC, created_at ASC` with item counts.
pub fn list_knowledge_categories(conn: &Connection) -> AppResult<Vec<KnowledgeCategory>> {
    let mut stmt = conn.prepare(
        "SELECT
            kc.id,
            kc.name,
            kc.icon,
            kc.color,
            kc.sort,
            kc.builtin,
            (SELECT COUNT(*) FROM knowledge_items ki WHERE ki.category_id = kc.id) AS item_count
         FROM knowledge_categories kc
         ORDER BY kc.sort ASC, kc.created_at ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        let sort_i64: i64 = row.get(4)?;
        let builtin_i64: i64 = row.get(5)?;
        let count_i64: i64 = row.get(6)?;
        Ok(KnowledgeCategory {
            id: row.get(0)?,
            name: row.get(1)?,
            icon: row.get(2)?,
            color: row.get(3)?,
            sort: i32::try_from(sort_i64).unwrap_or(0),
            builtin: builtin_i64 != 0,
            item_count: u32::try_from(count_i64).unwrap_or(0),
        })
    })?;
    let mut categories = Vec::new();
    for item in rows {
        categories.push(item?);
    }
    Ok(categories)
}

fn get_category_by_id(conn: &Connection, id: &str) -> AppResult<KnowledgeCategory> {
    let found = conn
        .query_row(
            "SELECT
                kc.id,
                kc.name,
                kc.icon,
                kc.color,
                kc.sort,
                kc.builtin,
                (SELECT COUNT(*) FROM knowledge_items ki WHERE ki.category_id = kc.id) AS item_count
             FROM knowledge_categories kc
             WHERE kc.id = ?1",
            params![id],
            |row| {
                let sort_i64: i64 = row.get(4)?;
                let builtin_i64: i64 = row.get(5)?;
                let count_i64: i64 = row.get(6)?;
                Ok(KnowledgeCategory {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    icon: row.get(2)?,
                    color: row.get(3)?,
                    sort: i32::try_from(sort_i64).unwrap_or(0),
                    builtin: builtin_i64 != 0,
                    item_count: u32::try_from(count_i64).unwrap_or(0),
                })
            },
        )
        .optional()?;
    found.ok_or_else(|| AppError::not_found("未找到指定的知识分类。"))
}

/// Creates or updates a knowledge category.
pub fn upsert_knowledge_category(
    conn: &Connection,
    payload: &UpsertKnowledgeCategoryPayload,
) -> AppResult<KnowledgeCategory> {
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 48 {
        return Err(AppError::validation("分类名称不能为空且不能超过 48 个字符。"));
    }

    let icon = payload
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("folder")
        .chars()
        .take(32)
        .collect::<String>();
    let color = payload
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("#6366f1")
        .chars()
        .take(24)
        .collect::<String>();
    let now = now_rfc3339();

    let requested_id = payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let target_id = if let Some(existing_id) = requested_id {
        let existing_sort: Option<i64> = conn
            .query_row(
                "SELECT sort FROM knowledge_categories WHERE id = ?1",
                params![existing_id],
                |row| row.get(0),
            )
            .optional()?;

        let duplicate: i64 = conn.query_row(
            "SELECT COUNT(*) FROM knowledge_categories WHERE name = ?1 COLLATE NOCASE AND id != ?2",
            params![name, existing_id],
            |row| row.get(0),
        )?;
        if duplicate > 0 {
            return Err(AppError::conflict("分类名称已存在，请使用其他名称。"));
        }

        if let Some(prev_sort) = existing_sort {
            let sort_val = payload.sort.map_or(prev_sort, i64::from);
            conn.execute(
                "UPDATE knowledge_categories
                 SET name = ?2, icon = ?3, color = ?4, sort = ?5, updated_at = ?6
                 WHERE id = ?1",
                params![existing_id, name, icon, color, sort_val, now],
            )?;
        } else {
            let max_sort: i64 = conn.query_row(
                "SELECT COALESCE(MAX(sort), 0) FROM knowledge_categories",
                [],
                |row| row.get(0),
            )?;
            let sort_val = payload.sort.map_or(max_sort + 10, i64::from);
            conn.execute(
                "INSERT INTO knowledge_categories (
                    id, name, icon, color, sort, builtin, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
                params![existing_id, name, icon, color, sort_val, now, now],
            )?;
        }
        existing_id.to_string()
    } else {
        let duplicate: i64 = conn.query_row(
            "SELECT COUNT(*) FROM knowledge_categories WHERE name = ?1 COLLATE NOCASE",
            params![name],
            |row| row.get(0),
        )?;
        if duplicate > 0 {
            return Err(AppError::conflict("分类名称已存在，请使用其他名称。"));
        }

        let max_sort: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort), 0) FROM knowledge_categories",
            [],
            |row| row.get(0),
        )?;
        let sort_val = payload.sort.map_or(max_sort + 10, i64::from);
        let generated_id = new_id("kcat");
        conn.execute(
            "INSERT INTO knowledge_categories (
                id, name, icon, color, sort, builtin, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![generated_id, name, icon, color, sort_val, now, now],
        )?;
        generated_id
    };

    get_category_by_id(conn, &target_id)
}

/// Reorders knowledge categories atomically according to the provided ID slice.
pub fn reorder_knowledge_categories(
    conn: &Connection,
    category_ids: &[String],
) -> AppResult<Vec<KnowledgeCategory>> {
    let now = now_rfc3339();
    conn.execute_batch("SAVEPOINT origicue_reorder_kcat;")?;
    let tx_res = (|| -> AppResult<()> {
        for (idx, raw_id) in category_ids.iter().enumerate() {
            let trimmed = raw_id.trim();
            if trimmed.is_empty() {
                continue;
            }
            let sort_val = i64::try_from((idx + 1) * 10).unwrap_or(i64::MAX);
            conn.execute(
                "UPDATE knowledge_categories SET sort = ?2, updated_at = ?3 WHERE id = ?1",
                params![trimmed, sort_val, now],
            )?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_reorder_kcat;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_reorder_kcat; RELEASE SAVEPOINT origicue_reorder_kcat;",
            );
            return Err(err);
        }
    }

    list_knowledge_categories(conn)
}

/// Deletes a knowledge category (protects `builtin = 1` rows); moves its items to uncategorized
/// (`category_id = NULL`) without deleting any items.
pub fn delete_knowledge_category(conn: &Connection, id: &str) -> AppResult<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("分类 ID 不能为空。"));
    }

    let builtin_opt: Option<i64> = conn
        .query_row(
            "SELECT builtin FROM knowledge_categories WHERE id = ?1",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()?;

    let Some(builtin_flag) = builtin_opt else {
        return Err(AppError::not_found("未找到指定的知识分类。"));
    };
    if builtin_flag != 0 {
        return Err(AppError::validation("内置分类受系统保护，不可删除。"));
    }

    let now = now_rfc3339();
    conn.execute_batch("SAVEPOINT origicue_del_kcat;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE knowledge_items SET category_id = NULL, updated_at = ?2 WHERE category_id = ?1",
            params![trimmed, now],
        )?;
        conn.execute(
            "DELETE FROM knowledge_categories WHERE id = ?1",
            params![trimmed],
        )?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_kcat;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_kcat; RELEASE SAVEPOINT origicue_del_kcat;",
            );
            Err(err)
        }
    }
}

// --- Tags Repository ---

/// Lists all knowledge tags with associated item counts, optionally filtered by substring `q`.
pub fn list_knowledge_tags(conn: &Connection, q: Option<&str>) -> AppResult<Vec<KnowledgeTag>> {
    let mut sql = String::from(
        "SELECT
            kt.id,
            kt.name,
            (SELECT COUNT(*) FROM knowledge_item_tags kit WHERE kit.tag_id = kt.id) AS item_count
         FROM knowledge_tags kt",
    );
    let mut binds: Vec<Value> = Vec::new();
    if let Some(keyword) = q.map(str::trim).filter(|s| !s.is_empty()) {
        sql.push_str(" WHERE kt.name LIKE ? ESCAPE '\\' COLLATE NOCASE");
        binds.push(Value::Text(escape_like_pattern(keyword)));
    }
    sql.push_str(" ORDER BY item_count DESC, kt.name COLLATE NOCASE ASC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(binds.iter()), |row| {
        let count_i64: i64 = row.get(2)?;
        Ok(KnowledgeTag {
            id: row.get(0)?,
            name: row.get(1)?,
            item_count: u32::try_from(count_i64).unwrap_or(0),
        })
    })?;

    let mut tags = Vec::new();
    for item in rows {
        tags.push(item?);
    }
    Ok(tags)
}

fn get_tag_by_id(conn: &Connection, id: &str) -> AppResult<KnowledgeTag> {
    let found = conn
        .query_row(
            "SELECT
                kt.id,
                kt.name,
                (SELECT COUNT(*) FROM knowledge_item_tags kit WHERE kit.tag_id = kt.id) AS item_count
             FROM knowledge_tags kt
             WHERE kt.id = ?1",
            params![id],
            |row| {
                let count_i64: i64 = row.get(2)?;
                Ok(KnowledgeTag {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    item_count: u32::try_from(count_i64).unwrap_or(0),
                })
            },
        )
        .optional()?;
    found.ok_or_else(|| AppError::not_found("未找到指定的标签。"))
}

fn list_item_ids_for_tag(conn: &Connection, tag_id: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT item_id FROM knowledge_item_tags WHERE tag_id = ?1",
    )?;
    let rows = stmt.query_map(params![tag_id], |row| row.get::<_, String>(0))?;
    let mut ids = Vec::new();
    for item in rows {
        ids.push(item?);
    }
    Ok(ids)
}

/// Renames a knowledge tag and refreshes `tags_text` + FTS5 on all affected items.
pub fn rename_knowledge_tag(
    conn: &Connection,
    id: &str,
    new_name: &str,
) -> AppResult<(KnowledgeTag, Vec<String>)> {
    let trimmed_id = id.trim();
    let trimmed_name = new_name.trim();
    if trimmed_id.is_empty() {
        return Err(AppError::validation("标签 ID 不能为空。"));
    }
    if trimmed_name.is_empty() || trimmed_name.chars().count() > 48 {
        return Err(AppError::validation("新标签名称不能为空且不能超过 48 个字符。"));
    }

    let _ = get_tag_by_id(conn, trimmed_id)?;
    let conflict: i64 = conn.query_row(
        "SELECT COUNT(*) FROM knowledge_tags WHERE name = ?1 COLLATE NOCASE AND id != ?2",
        params![trimmed_name, trimmed_id],
        |row| row.get(0),
    )?;
    if conflict > 0 {
        return Err(AppError::conflict("目标标签名已存在，如需整合请使用「合并标签」功能。"));
    }

    let affected_items = list_item_ids_for_tag(conn, trimmed_id)?;
    conn.execute_batch("SAVEPOINT origicue_rename_ktag;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE knowledge_tags SET name = ?2 WHERE id = ?1",
            params![trimmed_id, trimmed_name],
        )?;
        for item_id in &affected_items {
            refresh_item_tags_text(conn, item_id)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_rename_ktag;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_rename_ktag; RELEASE SAVEPOINT origicue_rename_ktag;",
            );
            return Err(err);
        }
    }

    let updated = get_tag_by_id(conn, trimmed_id)?;
    Ok((updated, affected_items))
}

/// Merges `source_tag_id` into `target_tag_id` (deduplicating item associations), deletes the
/// source tag, and refreshes `tags_text` + FTS5 on all affected items.
pub fn merge_knowledge_tags(
    conn: &Connection,
    source_tag_id: &str,
    target_tag_id: &str,
) -> AppResult<(KnowledgeTag, Vec<String>)> {
    let src_id = source_tag_id.trim();
    let dst_id = target_tag_id.trim();
    if src_id.is_empty() || dst_id.is_empty() {
        return Err(AppError::validation("源标签与目标标签 ID 均不能为空。"));
    }
    if src_id == dst_id {
        return Err(AppError::validation("源标签与目标标签不能相同。"));
    }

    let _ = get_tag_by_id(conn, src_id)?;
    let _ = get_tag_by_id(conn, dst_id)?;

    let affected_items = list_item_ids_for_tag(conn, src_id)?;
    conn.execute_batch("SAVEPOINT origicue_merge_ktag;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "INSERT OR IGNORE INTO knowledge_item_tags (item_id, tag_id)
             SELECT item_id, ?2 FROM knowledge_item_tags WHERE tag_id = ?1",
            params![src_id, dst_id],
        )?;
        conn.execute("DELETE FROM knowledge_tags WHERE id = ?1", params![src_id])?;
        for item_id in &affected_items {
            refresh_item_tags_text(conn, item_id)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_merge_ktag;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_merge_ktag; RELEASE SAVEPOINT origicue_merge_ktag;",
            );
            return Err(err);
        }
    }

    let target = get_tag_by_id(conn, dst_id)?;
    Ok((target, affected_items))
}

/// Deletes a knowledge tag and refreshes `tags_text` + FTS5 on all affected items.
pub fn delete_knowledge_tag(conn: &Connection, id: &str) -> AppResult<Vec<String>> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("标签 ID 不能为空。"));
    }
    let _ = get_tag_by_id(conn, trimmed)?;

    let affected_items = list_item_ids_for_tag(conn, trimmed)?;
    conn.execute_batch("SAVEPOINT origicue_del_ktag;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute("DELETE FROM knowledge_tags WHERE id = ?1", params![trimmed])?;
        for item_id in &affected_items {
            refresh_item_tags_text(conn, item_id)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_ktag;")?;
            Ok(affected_items)
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_ktag; RELEASE SAVEPOINT origicue_del_ktag;",
            );
            Err(err)
        }
    }
}

// --- Cross-module Helpers for `rust-providers` (`linkmeta` & `organize`) ---

/// Persists fetched `LinkMetadata` onto an existing knowledge item (stripping local absolute paths
/// before DB storage). If the item's `title` is empty and `metadata.title` is present, fills it
/// without touching existing user content or `source_url`.
pub fn update_knowledge_link_metadata(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
    metadata: &LinkMetadata,
) -> AppResult<KnowledgeItem> {
    let existing = get_knowledge_item(conn, state, item_id)?;
    let sanitized_meta = sanitize_link_metadata_for_db(metadata);
    let meta_json = serde_json::to_string(&sanitized_meta)?;

    let next_title = if existing.title.trim().is_empty() {
        metadata
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(200).collect::<String>())
            .unwrap_or(existing.title)
    } else {
        existing.title
    };

    let next_domain = existing
        .source_domain
        .clone()
        .or_else(|| extract_domain_from_url(existing.source_url.as_deref()))
        .or_else(|| extract_domain_from_url(metadata.canonical_url.as_deref()));

    conn.execute(
        "UPDATE knowledge_items
         SET title = ?2, source_domain = ?3, link_metadata_json = ?4, updated_at = ?5
         WHERE id = ?1",
        params![existing.id, next_title, next_domain, meta_json, now_rfc3339()],
    )?;

    get_knowledge_item(conn, state, &existing.id)
}

fn match_existing_category_id(
    conn: &Connection,
    desired_name: &str,
    existing_fallback: Option<String>,
) -> AppResult<Option<String>> {
    let trimmed = desired_name.trim();
    if !trimmed.is_empty() {
        let exact: Option<String> = conn
            .query_row(
                "SELECT id FROM knowledge_categories WHERE name = ?1 COLLATE NOCASE",
                params![trimmed],
                |row| row.get(0),
            )
            .optional()?;
        if exact.is_some() {
            return Ok(exact);
        }
    }

    // Fallback to "随想待办" if present, else first category by sort order, never auto-creating!
    let default_cat: Option<String> = conn
        .query_row(
            "SELECT id FROM knowledge_categories WHERE name = ?1 COLLATE NOCASE",
            params![FALLBACK_CATEGORY_NAME],
            |row| row.get(0),
        )
        .optional()?;
    if default_cat.is_some() {
        return Ok(default_cat);
    }

    let first_cat: Option<String> = conn
        .query_row(
            "SELECT id FROM knowledge_categories ORDER BY sort ASC, created_at ASC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(first_cat.or(existing_fallback))
}

/// Prevents AI organization from downgrading media-backed items (images/videos) into plain notes.
fn resolve_safe_organized_kind(
    existing: &KnowledgeItem,
    suggested: KnowledgeItemKind,
) -> KnowledgeItemKind {
    let has_video = existing
        .media
        .iter()
        .any(|m| m.media_type == MediaKind::Video);
    let has_image = existing
        .media
        .iter()
        .any(|m| m.media_type == MediaKind::Image);
    let has_text_or_url = !existing.content.trim().is_empty() || existing.source_url.is_some();

    if has_video {
        return match suggested {
            KnowledgeItemKind::Video | KnowledgeItemKind::Mixed | KnowledgeItemKind::Prompt => {
                suggested
            }
            _ => {
                if has_text_or_url {
                    KnowledgeItemKind::Mixed
                } else {
                    KnowledgeItemKind::Video
                }
            }
        };
    }

    if has_image {
        return match suggested {
            KnowledgeItemKind::Image | KnowledgeItemKind::Mixed | KnowledgeItemKind::Prompt => {
                suggested
            }
            _ => {
                if has_text_or_url {
                    KnowledgeItemKind::Mixed
                } else {
                    KnowledgeItemKind::Image
                }
            }
        };
    }

    suggested
}

/// Applies an AI `OrganizeResult` to an existing knowledge item inside a transaction:
/// - Always saves `PreOrganizeSnapshot` before mutating for one-click undo;
/// - NEVER modifies `content` or `source_url`;
/// - Matches `category_name` strictly against existing categories (never auto-creates categories);
/// - Protects media-backed items from being downgraded into plain `note`;
/// - Persists `organized_by` / `organized_at`;
/// - Updates tags and refreshes `tags_text` + FTS5;
/// - Marks `status = 'organized'`.
pub fn apply_knowledge_organize_result(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
    result: &OrganizeResult,
) -> AppResult<KnowledgeItem> {
    apply_knowledge_organize_result_with_meta(conn, state, item_id, result, false, None)
}

/// Variant of `apply_knowledge_organize_result` that optionally preserves a non-empty manually
/// written title when `preserve_existing_title` is `true`.
pub fn apply_knowledge_organize_result_with_options(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
    result: &OrganizeResult,
    preserve_existing_title: bool,
) -> AppResult<KnowledgeItem> {
    apply_knowledge_organize_result_with_meta(
        conn,
        state,
        item_id,
        result,
        preserve_existing_title,
        None,
    )
}

/// Full variant that also records `organized_by` (`provider / model`) and `organized_at`.
pub fn apply_knowledge_organize_result_with_meta(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
    result: &OrganizeResult,
    preserve_existing_title: bool,
    organized_by: Option<&str>,
) -> AppResult<KnowledgeItem> {
    let existing = get_knowledge_item(conn, state, item_id)?;

    let snapshot = PreOrganizeSnapshot {
        title: existing.title.clone(),
        summary: existing.summary.clone(),
        category_id: existing.category_id.clone(),
        tags: existing.tags.iter().map(|t| t.name.clone()).collect(),
        status: existing.status,
        kind: existing.kind,
        organized_by: existing.organized_by.clone(),
        organized_at: existing.organized_at.clone(),
    };
    let snapshot_json = serde_json::to_string(&snapshot)?;

    let next_title = if preserve_existing_title && !existing.title.trim().is_empty() {
        existing.title.clone()
    } else {
        let candidate = result.title.trim();
        if candidate.is_empty() {
            existing.title.clone()
        } else {
            candidate.chars().take(200).collect()
        }
    };

    let next_summary = {
        let candidate = result.summary.trim();
        if candidate.is_empty() {
            existing.summary.clone()
        } else {
            candidate.to_string()
        }
    };

    let safe_kind = resolve_safe_organized_kind(&existing, result.suggested_kind);
    let matched_category_id =
        match_existing_category_id(conn, &result.category_name, existing.category_id.clone())?;
    let curated_tags = sanitize_tags(&result.tags);
    let now = now_rfc3339();
    let organized_by_clean = organized_by
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(160).collect::<String>());

    conn.execute_batch("SAVEPOINT origicue_apply_organize;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE knowledge_items SET
                title = ?2,
                summary = ?3,
                category_id = ?4,
                kind = ?5,
                status = ?6,
                organized_by = ?7,
                organized_at = ?8,
                pre_organize_snapshot_json = ?9,
                updated_at = ?10
             WHERE id = ?1",
            params![
                existing.id,
                next_title,
                next_summary,
                matched_category_id,
                knowledge_kind_to_str(safe_kind),
                knowledge_status_to_str(KnowledgeItemStatus::Organized),
                organized_by_clean,
                now,
                snapshot_json,
                now,
            ],
        )?;

        if !curated_tags.is_empty() {
            replace_item_tags(conn, &existing.id, &curated_tags)?;
        }
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_apply_organize;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_apply_organize; RELEASE SAVEPOINT origicue_apply_organize;",
            );
            return Err(err);
        }
    }

    get_knowledge_item(conn, state, &existing.id)
}

/// Restores a knowledge item's title, summary, category, tags, status, kind, and organize audit
/// fields from its saved `PreOrganizeSnapshot` and clears the snapshot.
pub fn undo_knowledge_organize(
    conn: &Connection,
    state: &AppState,
    item_id: &str,
) -> AppResult<KnowledgeItem> {
    let existing = get_knowledge_item(conn, state, item_id)?;
    let Some(snapshot) = existing.pre_organize_snapshot else {
        return Err(AppError::validation("该条目没有可撤销的最近一次 AI 整理记录。"));
    };

    // Guard against foreign-key error if the original category was deleted since organizing
    let restored_category_id = match snapshot.category_id.as_deref() {
        Some(cid) if category_exists(conn, cid)? => Some(cid.to_string()),
        _ => None,
    };
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_undo_organize;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE knowledge_items SET
                title = ?2,
                summary = ?3,
                category_id = ?4,
                status = ?5,
                kind = ?6,
                organized_by = ?7,
                organized_at = ?8,
                pre_organize_snapshot_json = NULL,
                updated_at = ?9
             WHERE id = ?1",
            params![
                existing.id,
                snapshot.title,
                snapshot.summary,
                restored_category_id,
                knowledge_status_to_str(snapshot.status),
                knowledge_kind_to_str(snapshot.kind),
                snapshot.organized_by,
                snapshot.organized_at,
                now,
            ],
        )?;
        replace_item_tags(conn, &existing.id, &snapshot.tags)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_undo_organize;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_undo_organize; RELEASE SAVEPOINT origicue_undo_organize;",
            );
            return Err(err);
        }
    }

    get_knowledge_item(conn, state, &existing.id)
}

// --- Bidirectional Reverse / Project Bridging ---

/// Archives a `ReverseResult` into the Personal Knowledge Base as a `prompt` item.
pub fn save_reverse_to_knowledge(
    conn: &Connection,
    state: &AppState,
    payload: &SaveReverseToKnowledgePayload,
) -> AppResult<KnowledgeItem> {
    let rev = &payload.reverse_result;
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
        .unwrap_or("反推提示词收藏")
        .to_string();

    let mut content_parts = Vec::new();
    if !rev.prompt_en.trim().is_empty() {
        content_parts.push(format!("### 英文提示词 (Prompt EN)\n{}", rev.prompt_en.trim()));
    }
    if !rev.prompt_zh.trim().is_empty() {
        content_parts.push(format!("### 中文提示词 (Prompt ZH)\n{}", rev.prompt_zh.trim()));
    }
    if !rev.negative_prompt.trim().is_empty() {
        content_parts.push(format!(
            "### 负向提示词 (Negative Prompt)\n{}",
            rev.negative_prompt.trim()
        ));
    }
    if let Some(ref mj) = rev.target_presets.midjourney {
        if !mj.trim().is_empty() {
            content_parts.push(format!("### Midjourney 预设\n{}", mj.trim()));
        }
    }
    if let Some(ref sd) = rev.target_presets.stable_diffusion {
        if !sd.trim().is_empty() {
            content_parts.push(format!("### Stable Diffusion 预设\n{}", sd.trim()));
        }
    }
    if let Some(ref sora) = rev.target_presets.sora {
        if !sora.trim().is_empty() {
            content_parts.push(format!("### Sora 预设\n{}", sora.trim()));
        }
    }
    if let Some(ref veo) = rev.target_presets.veo {
        if !veo.trim().is_empty() {
            content_parts.push(format!("### Veo 预设\n{}", veo.trim()));
        }
    }
    let content = content_parts.join("\n\n");

    let summary_source = if !rev.prompt_zh.trim().is_empty() {
        rev.prompt_zh.trim()
    } else {
        rev.prompt_en.trim()
    };
    let summary: String = {
        let compact = summary_source
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if compact.chars().count() > 160 {
            let truncated: String = compact.chars().take(157).collect();
            format!("{truncated}...")
        } else {
            compact
        }
    };

    let mut media_paths = Vec::new();
    if !rev.media_path.trim().is_empty() {
        media_paths.push(rev.media_path.clone());
    }

    let resolved_category_id = match payload
        .category_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(cid) => Some(cid.to_string()),
        None => conn
            .query_row(
                "SELECT id FROM knowledge_categories WHERE name = 'AI 提示词' COLLATE NOCASE",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
    };

    let tags = payload.tags.clone().unwrap_or_else(|| rev.tags.clone());

    create_knowledge_item(
        conn,
        state,
        &CreateKnowledgeItemPayload {
            kind: Some(KnowledgeItemKind::Prompt),
            title: Some(title),
            content: Some(content),
            summary: Some(summary),
            source_url: None,
            link_metadata: None,
            status: Some(payload.status.unwrap_or(KnowledgeItemStatus::Inbox)),
            category_id: resolved_category_id,
            tags: Some(tags),
            media_paths: Some(media_paths),
            captured_via: Some(KnowledgeCaptureSource::ReverseResult),
            pinned: Some(false),
            favorite: Some(false),
            source_project_prompt_id: None,
        },
    )
}

fn is_mostly_ascii(text: &str) -> bool {
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    if total == 0 {
        return true;
    }
    let ascii_count = text
        .chars()
        .filter(|c| !c.is_whitespace() && c.is_ascii())
        .count();
    ascii_count * 10 >= total * 7
}

fn extract_section(content: &str, heading_prefix: &str) -> Option<String> {
    let mut collecting = false;
    let mut lines = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("### ") {
            if collecting {
                break;
            }
            if rest.starts_with(heading_prefix) {
                collecting = true;
            }
            continue;
        }
        if collecting {
            lines.push(line);
        }
    }
    let joined = lines.join("\n").trim().to_string();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

/// Promotes a knowledge item into a project prompt (creating v1 or appending a new version to an
/// existing prompt) and records bidirectional provenance on the knowledge item.
pub fn save_knowledge_to_project(
    conn: &Connection,
    state: &AppState,
    payload: &SaveKnowledgeToProjectPayload,
) -> AppResult<PromptDetail> {
    let item = get_knowledge_item(conn, state, &payload.item_id)?;
    let project_id = payload.project_id.trim();
    if project_id.is_empty() || !projects_repo::project_exists(conn, project_id)? {
        return Err(AppError::not_found("目标项目不存在，请重新选择有效项目。"));
    }

    let extracted_en = extract_section(&item.content, "英文提示词");
    let extracted_zh = extract_section(&item.content, "中文提示词");
    let extracted_neg = extract_section(&item.content, "负向提示词").unwrap_or_default();

    let (prompt_en, prompt_zh) = if extracted_en.is_some() || extracted_zh.is_some() {
        (extracted_en.unwrap_or_default(), extracted_zh.unwrap_or_default())
    } else {
        let body = if !item.content.trim().is_empty() {
            item.content.trim().to_string()
        } else if !item.summary.trim().is_empty() {
            item.summary.trim().to_string()
        } else {
            item.title.clone()
        };
        if is_mostly_ascii(&body) {
            (body, item.summary.clone())
        } else {
            (String::new(), body)
        }
    };

    let first_media = item.media.first().map(|m| m.media_path.clone());
    let inferred_modality = payload.modality.unwrap_or_else(|| match item.kind {
        KnowledgeItemKind::Video => PromptModality::Video,
        KnowledgeItemKind::Image => PromptModality::Image,
        KnowledgeItemKind::Note | KnowledgeItemKind::Link => PromptModality::Text,
        KnowledgeItemKind::Prompt | KnowledgeItemKind::Mixed => match item.media.first() {
            Some(m) if m.media_type == MediaKind::Video => PromptModality::Video,
            Some(_) => PromptModality::Image,
            None => PromptModality::Text,
        },
    });

    let tags = payload
        .tags
        .clone()
        .unwrap_or_else(|| item.tags.iter().map(|t| t.name.clone()).collect());
    let title = payload
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            if item.title.trim().is_empty() {
                "来自知识库的提示词".to_string()
            } else {
                item.title.clone()
            }
        });
    let changelog = payload
        .changelog
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| "由个人知识库转存".to_string());

    let detail = if let Some(target_prompt_id) = payload
        .target_prompt_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let existing_prompt = prompts_repo::get_prompt(conn, state, target_prompt_id)?;
        if existing_prompt.project_id != project_id {
            return Err(AppError::validation("所选目标提示词不属于当前项目。"));
        }
        prompts_repo::create_prompt_version(
            conn,
            state,
            target_prompt_id,
            &CreatePromptVersionPayload {
                prompt_en: Some(prompt_en),
                prompt_zh: Some(prompt_zh),
                negative_prompt: Some(extracted_neg),
                system_prompt: None,
                structured_tags: None,
                target_presets: None,
                media_path: first_media,
                thumbnail_path: None,
                provider_id: None,
                model_used: None,
                changelog: Some(changelog),
            },
        )?
    } else {
        prompts_repo::create_prompt(
            conn,
            state,
            &CreatePromptPayload {
                project_id: project_id.to_string(),
                title,
                modality: Some(inferred_modality),
                target_model: payload.target_model.clone(),
                tags: Some(tags),
                source_type: Some(PromptSourceType::Manual),
                prompt_en: Some(prompt_en),
                prompt_zh: Some(prompt_zh),
                negative_prompt: Some(extracted_neg),
                system_prompt: None,
                structured_tags: None,
                target_presets: None,
                media_path: first_media,
                thumbnail_path: None,
                provider_id: None,
                model_used: None,
                changelog: Some(changelog),
            },
        )?
    };

    let _ = conn.execute(
        "UPDATE knowledge_items SET source_project_prompt_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![item.id, detail.id, now_rfc3339()],
    );

    Ok(detail)
}
