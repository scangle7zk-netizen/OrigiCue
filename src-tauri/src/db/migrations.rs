//! Idempotent versioned SQLite schema migrations (v1 core -> v7 custom boards & series maps).
//! Owned by `rust-core`.

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_initial_schema",
        sql: r"
CREATE TABLE IF NOT EXISTS app_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    id TEXT PRIMARY KEY CHECK (id = 'default'),
    image_provider_id TEXT NOT NULL,
    image_model TEXT NOT NULL,
    video_provider_id TEXT NOT NULL,
    video_model TEXT NOT NULL,
    default_style_bias TEXT NOT NULL,
    max_video_size_mb INTEGER NOT NULL,
    max_video_duration_sec INTEGER NOT NULL,
    video_keyframe_count INTEGER NOT NULL,
    ffmpeg_custom_path TEXT,
    minimize_to_tray_on_close INTEGER NOT NULL DEFAULT 1,
    global_shortcut TEXT NOT NULL,
    theme TEXT NOT NULL DEFAULT 'system',
    default_project_id TEXT,
    enable_experimental_cli_bridge INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS provider_configs (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    base_url TEXT,
    default_model TEXT NOT NULL,
    available_models_json TEXT NOT NULL DEFAULT '[]',
    timeout_sec INTEGER NOT NULL DEFAULT 60,
    cli_command TEXT,
    cli_args_template_json TEXT,
    extra_headers_json TEXT,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_configs_builtin_updated
    ON provider_configs(builtin DESC, updated_at DESC);

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    readme TEXT NOT NULL DEFAULT '',
    cover_media_path TEXT,
    category TEXT NOT NULL DEFAULT 'GENERAL',
    tags_json TEXT NOT NULL DEFAULT '[]',
    visibility TEXT NOT NULL DEFAULT 'PRIVATE',
    is_open_source INTEGER NOT NULL DEFAULT 0,
    license TEXT NOT NULL DEFAULT 'All-Rights-Reserved',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_projects_updated_at
    ON projects(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_projects_category
    ON projects(category);
CREATE INDEX IF NOT EXISTS idx_projects_visibility_open
    ON projects(visibility, is_open_source);

CREATE TABLE IF NOT EXISTS prompts (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    modality TEXT NOT NULL DEFAULT 'IMAGE',
    target_model TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    source_type TEXT NOT NULL DEFAULT 'MANUAL',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_prompts_project_updated
    ON prompts(project_id, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_prompts_modality
    ON prompts(modality);

CREATE TABLE IF NOT EXISTS prompt_versions (
    id TEXT PRIMARY KEY,
    prompt_id TEXT NOT NULL,
    version_number INTEGER NOT NULL,
    prompt_en TEXT NOT NULL DEFAULT '',
    prompt_zh TEXT NOT NULL DEFAULT '',
    negative_prompt TEXT NOT NULL DEFAULT '',
    system_prompt TEXT NOT NULL DEFAULT '',
    structured_tags_json TEXT NOT NULL DEFAULT '{}',
    target_presets_json TEXT,
    media_path TEXT,
    thumbnail_path TEXT,
    provider_id TEXT,
    model_used TEXT,
    changelog TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(prompt_id, version_number),
    FOREIGN KEY (prompt_id) REFERENCES prompts(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_prompt_versions_prompt_ver
    ON prompt_versions(prompt_id, version_number DESC);

CREATE TABLE IF NOT EXISTS media_assets (
    id TEXT PRIMARY KEY,
    media_kind TEXT NOT NULL,
    relative_path TEXT NOT NULL UNIQUE,
    thumbnail_relative_path TEXT,
    original_filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    width INTEGER,
    height INTEGER,
    duration_sec REAL,
    ffmpeg_used INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_assets_kind_created
    ON media_assets(media_kind, created_at DESC);
",
    },
    Migration {
        version: 2,
        name: "0002_knowledge_base_v1",
        sql: r"
ALTER TABLE app_settings
    ADD COLUMN default_organize_provider_id TEXT NOT NULL DEFAULT 'builtin-mock';
ALTER TABLE app_settings
    ADD COLUMN default_organize_model TEXT NOT NULL DEFAULT 'mock-v1';
ALTER TABLE app_settings
    ADD COLUMN dropzone_enabled INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS knowledge_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    icon TEXT NOT NULL DEFAULT 'folder',
    color TEXT NOT NULL DEFAULT '#6366f1',
    sort INTEGER NOT NULL DEFAULT 0,
    builtin INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_knowledge_categories_sort
    ON knowledge_categories(sort ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS knowledge_items (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL DEFAULT 'note',
    title TEXT NOT NULL DEFAULT '',
    content TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '',
    source_url TEXT,
    link_metadata_json TEXT,
    status TEXT NOT NULL DEFAULT 'inbox',
    category_id TEXT REFERENCES knowledge_categories(id) ON DELETE SET NULL,
    captured_via TEXT NOT NULL DEFAULT 'main_bar',
    pinned INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0,
    tags_text TEXT NOT NULL DEFAULT '',
    pre_organize_snapshot_json TEXT,
    source_project_prompt_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_knowledge_items_status_updated
    ON knowledge_items(status, pinned DESC, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_knowledge_items_category_updated
    ON knowledge_items(category_id, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_knowledge_items_kind_updated
    ON knowledge_items(kind, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_knowledge_items_created
    ON knowledge_items(created_at DESC);

CREATE TABLE IF NOT EXISTS knowledge_media (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
    media_path TEXT NOT NULL,
    media_type TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_knowledge_media_item_order
    ON knowledge_media(item_id, sort_order ASC);

CREATE TABLE IF NOT EXISTS knowledge_tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS knowledge_item_tags (
    item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES knowledge_tags(id) ON DELETE CASCADE,
    PRIMARY KEY (item_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_knowledge_item_tags_tag
    ON knowledge_item_tags(tag_id, item_id);

CREATE VIRTUAL TABLE IF NOT EXISTS knowledge_items_fts USING fts5(
    title,
    content,
    summary,
    source_url,
    tags_text,
    content='knowledge_items',
    content_rowid='rowid',
    tokenize='trigram'
);

CREATE TRIGGER IF NOT EXISTS knowledge_items_ai AFTER INSERT ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(rowid, title, content, summary, source_url, tags_text)
  VALUES (new.rowid, new.title, new.content, new.summary, COALESCE(new.source_url, ''), new.tags_text);
END;

CREATE TRIGGER IF NOT EXISTS knowledge_items_ad AFTER DELETE ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(knowledge_items_fts, rowid, title, content, summary, source_url, tags_text)
  VALUES ('delete', old.rowid, old.title, old.content, old.summary, COALESCE(old.source_url, ''), old.tags_text);
END;

CREATE TRIGGER IF NOT EXISTS knowledge_items_au AFTER UPDATE ON knowledge_items BEGIN
  INSERT INTO knowledge_items_fts(knowledge_items_fts, rowid, title, content, summary, source_url, tags_text)
  VALUES ('delete', old.rowid, old.title, old.content, old.summary, COALESCE(old.source_url, ''), old.tags_text);
  INSERT INTO knowledge_items_fts(rowid, title, content, summary, source_url, tags_text)
  VALUES (new.rowid, new.title, new.content, new.summary, COALESCE(new.source_url, ''), new.tags_text);
END;
",
    },
    Migration {
        version: 3,
        name: "0003_knowledge_audit_fields",
        sql: r"
ALTER TABLE knowledge_items ADD COLUMN source_domain TEXT;
ALTER TABLE knowledge_items ADD COLUMN organized_by TEXT;
ALTER TABLE knowledge_items ADD COLUMN organized_at TEXT;

CREATE INDEX IF NOT EXISTS idx_knowledge_items_source_domain
    ON knowledge_items(source_domain);
",
    },
    Migration {
        version: 4,
        name: "0004_ui_mode_minimal",
        sql: r"
ALTER TABLE app_settings
    ADD COLUMN ui_mode TEXT NOT NULL DEFAULT 'standard';
",
    },
    Migration {
        version: 5,
        name: "0005_updater_settings",
        sql: r"
ALTER TABLE app_settings
    ADD COLUMN auto_check_updates INTEGER NOT NULL DEFAULT 1;
ALTER TABLE app_settings
    ADD COLUMN update_endpoint_url TEXT;
ALTER TABLE app_settings
    ADD COLUMN skipped_update_version TEXT;
ALTER TABLE app_settings
    ADD COLUMN last_update_check_at TEXT;
",
    },
    Migration {
        version: 6,
        name: "0006_knowledge_selection_settings",
        sql: r"
ALTER TABLE app_settings
    ADD COLUMN knowledge_ctrl_drag_select INTEGER NOT NULL DEFAULT 1;
ALTER TABLE app_settings
    ADD COLUMN knowledge_shift_range_select INTEGER NOT NULL DEFAULT 1;
ALTER TABLE app_settings
    ADD COLUMN knowledge_quick_trash_visible INTEGER NOT NULL DEFAULT 0;
",
    },
    Migration {
        version: 7,
        name: "0007_custom_boards",
        sql: r"
CREATE TABLE IF NOT EXISTS custom_boards (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    icon TEXT NOT NULL DEFAULT 'layout-grid',
    color TEXT NOT NULL DEFAULT '#6366f1',
    template_id TEXT,
    default_view TEXT NOT NULL DEFAULT 'cards',
    fields_json TEXT NOT NULL DEFAULT '[]',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_boards_sort
    ON custom_boards(sort_order ASC, updated_at DESC);

CREATE TABLE IF NOT EXISTS custom_board_items (
    id TEXT PRIMARY KEY,
    board_id TEXT NOT NULL REFERENCES custom_boards(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    subtitle TEXT NOT NULL DEFAULT '',
    summary TEXT NOT NULL DEFAULT '',
    cover_media_path TEXT,
    field_values_json TEXT NOT NULL DEFAULT '{}',
    tags_json TEXT NOT NULL DEFAULT '[]',
    linked_knowledge_ids_json TEXT NOT NULL DEFAULT '[]',
    pinned INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_board_items_board_updated
    ON custom_board_items(board_id, pinned DESC, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_custom_board_items_board_sort
    ON custom_board_items(board_id, sort_order ASC, updated_at DESC);

CREATE TABLE IF NOT EXISTS custom_board_maps (
    id TEXT PRIMARY KEY,
    board_id TEXT NOT NULL REFERENCES custom_boards(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT 'LR',
    viewport_json TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_board_maps_board_sort
    ON custom_board_maps(board_id, sort_order ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS custom_board_map_nodes (
    id TEXT PRIMARY KEY,
    map_id TEXT NOT NULL REFERENCES custom_board_maps(id) ON DELETE CASCADE,
    node_type TEXT NOT NULL,
    item_id TEXT REFERENCES custom_board_items(id) ON DELETE CASCADE,
    parent_group_id TEXT REFERENCES custom_board_map_nodes(id) ON DELETE SET NULL,
    label TEXT NOT NULL DEFAULT '',
    note_text TEXT NOT NULL DEFAULT '',
    color TEXT,
    x REAL NOT NULL DEFAULT 0,
    y REAL NOT NULL DEFAULT 0,
    width REAL,
    height REAL,
    z_index INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_board_map_nodes_map
    ON custom_board_map_nodes(map_id, z_index ASC, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_custom_board_map_nodes_item
    ON custom_board_map_nodes(item_id);

CREATE TABLE IF NOT EXISTS custom_board_map_edges (
    id TEXT PRIMARY KEY,
    map_id TEXT NOT NULL REFERENCES custom_board_maps(id) ON DELETE CASCADE,
    source_node_id TEXT NOT NULL REFERENCES custom_board_map_nodes(id) ON DELETE CASCADE,
    target_node_id TEXT NOT NULL REFERENCES custom_board_map_nodes(id) ON DELETE CASCADE,
    edge_type TEXT NOT NULL DEFAULT 'related',
    label TEXT NOT NULL DEFAULT '',
    animated INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_board_map_edges_map
    ON custom_board_map_edges(map_id, created_at ASC);
",
    },
];

/// Configures SQLite pragmas (`WAL`, `foreign_keys = ON`, `busy_timeout`) and applies
/// all pending schema migrations idempotently inside savepoints.
pub fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
             version INTEGER PRIMARY KEY,
             name TEXT NOT NULL,
             applied_at TEXT NOT NULL
         );",
    )?;

    for migration in MIGRATIONS {
        let already_applied: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                params![migration.version],
                |row| row.get(0),
            )
            .optional()?;

        if already_applied.is_some() {
            continue;
        }

        let savepoint = format!("origicue_mig_{}", migration.version);
        conn.execute_batch(&format!("SAVEPOINT {savepoint};"))?;

        let apply_result = (|| -> AppResult<()> {
            conn.execute_batch(migration.sql)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, Utc::now().to_rfc3339()],
            )?;
            Ok(())
        })();

        match apply_result {
            Ok(()) => {
                conn.execute_batch(&format!("RELEASE SAVEPOINT {savepoint};"))?;
            }
            Err(err) => {
                let _ = conn.execute_batch(&format!(
                    "ROLLBACK TO SAVEPOINT {savepoint}; RELEASE SAVEPOINT {savepoint};"
                ));
                return Err(AppError::db(format!(
                    "执行数据库迁移 {} ({}) 失败: {}",
                    migration.version, migration.name, err.message
                )));
            }
        }
    }

    Ok(())
}

/// Returns the latest applied migration version (`0` if none).
pub fn current_schema_version(conn: &Connection) -> AppResult<i64> {
    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    Ok(version)
}
