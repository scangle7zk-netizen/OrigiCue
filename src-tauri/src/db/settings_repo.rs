//! SQLite repository for `app_settings` and `provider_configs`.
//! Owned by `rust-core`.
//!
//! Security rule: `provider_configs` NEVER stores plaintext API keys; `has_api_key` and
//! `masked_api_key` are derived at runtime from Windows Credential Manager (`secrets`).

use std::collections::HashMap;

use reqwest::Url;
use rusqlite::{params, Connection, OptionalExtension, Row};
use semver::Version;

use crate::error::{sanitize_sensitive_text, AppError, AppResult};
use crate::models::{
    AppSettings, ProviderCapabilities, ProviderConfig, UpsertProviderPayload, PROVIDER_ID_MOCK,
};
use crate::secrets;

use super::{
    new_id, now_rfc3339, parse_provider_kind, parse_style_bias, parse_theme_mode, parse_ui_mode,
    provider_kind_to_str, style_bias_to_str, theme_mode_to_str, ui_mode_to_str,
};

const DEFAULT_TIMEOUT_SEC: u32 = 60;
const MIN_TIMEOUT_SEC: u32 = 5;
const MAX_TIMEOUT_SEC: u32 = 600;

/// Reads the singleton `AppSettings` row from SQLite (falls back to `AppSettings::default()` if absent).
pub fn get_app_settings(conn: &Connection) -> AppResult<AppSettings> {
    let row_opt = conn
        .query_row(
            "SELECT
                image_provider_id,
                image_model,
                video_provider_id,
                video_model,
                default_style_bias,
                max_video_size_mb,
                max_video_duration_sec,
                video_keyframe_count,
                ffmpeg_custom_path,
                minimize_to_tray_on_close,
                global_shortcut,
                theme,
                default_project_id,
                enable_experimental_cli_bridge,
                default_organize_provider_id,
                default_organize_model,
                dropzone_enabled,
                ui_mode,
                auto_check_updates,
                update_endpoint_url,
                skipped_update_version,
                last_update_check_at,
                knowledge_ctrl_drag_select,
                knowledge_shift_range_select,
                knowledge_quick_trash_visible,
                updated_at
             FROM app_settings
             WHERE id = 'default'",
            [],
            |row| {
                let style_raw: String = row.get(4)?;
                let max_size: i64 = row.get(5)?;
                let max_dur: i64 = row.get(6)?;
                let kf_count: i64 = row.get(7)?;
                let min_tray: i64 = row.get(9)?;
                let theme_raw: String = row.get(11)?;
                let exp_cli: i64 = row.get(13)?;
                let dropzone_int: i64 = row.get(16)?;
                let ui_mode_raw: String = row.get(17)?;
                let auto_check_int: i64 = row.get(18)?;
                let ctrl_drag_int: i64 = row.get(22)?;
                let shift_range_int: i64 = row.get(23)?;
                let quick_trash_int: i64 = row.get(24)?;

                Ok(AppSettings {
                    image_provider_id: row.get(0)?,
                    image_model: row.get(1)?,
                    video_provider_id: row.get(2)?,
                    video_model: row.get(3)?,
                    default_style_bias: parse_style_bias(&style_raw),
                    max_video_size_mb: u32::try_from(max_size).unwrap_or(200),
                    max_video_duration_sec: u32::try_from(max_dur).unwrap_or(180),
                    video_keyframe_count: u32::try_from(kf_count).unwrap_or(6),
                    ffmpeg_custom_path: row.get(8)?,
                    minimize_to_tray_on_close: min_tray != 0,
                    global_shortcut: row.get(10)?,
                    theme: parse_theme_mode(&theme_raw),
                    default_project_id: row.get(12)?,
                    enable_experimental_cli_bridge: exp_cli != 0,
                    default_organize_provider_id: row.get(14)?,
                    default_organize_model: row.get(15)?,
                    dropzone_enabled: dropzone_int != 0,
                    ui_mode: parse_ui_mode(&ui_mode_raw),
                    auto_check_updates: auto_check_int != 0,
                    update_endpoint_url: row.get(19)?,
                    skipped_update_version: row.get(20)?,
                    last_update_check_at: row.get(21)?,
                    knowledge_ctrl_drag_select: ctrl_drag_int != 0,
                    knowledge_shift_range_select: shift_range_int != 0,
                    knowledge_quick_trash_visible: quick_trash_int != 0,
                    updated_at: row.get(25)?,
                })
            },
        )
        .optional()?;

    Ok(row_opt.unwrap_or_default())
}

/// Persists the singleton `AppSettings` row in SQLite and returns the stored settings.
pub fn save_app_settings(conn: &Connection, settings: &AppSettings) -> AppResult<AppSettings> {
    let mut updated = settings.clone();
    updated.updated_at = now_rfc3339();

    conn.execute(
        "INSERT INTO app_settings (
            id,
            image_provider_id,
            image_model,
            video_provider_id,
            video_model,
            default_style_bias,
            max_video_size_mb,
            max_video_duration_sec,
            video_keyframe_count,
            ffmpeg_custom_path,
            minimize_to_tray_on_close,
            global_shortcut,
            theme,
            default_project_id,
            enable_experimental_cli_bridge,
            default_organize_provider_id,
            default_organize_model,
            dropzone_enabled,
            ui_mode,
            auto_check_updates,
            update_endpoint_url,
            skipped_update_version,
            last_update_check_at,
            knowledge_ctrl_drag_select,
            knowledge_shift_range_select,
            knowledge_quick_trash_visible,
            updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)
        ON CONFLICT(id) DO UPDATE SET
            image_provider_id = excluded.image_provider_id,
            image_model = excluded.image_model,
            video_provider_id = excluded.video_provider_id,
            video_model = excluded.video_model,
            default_style_bias = excluded.default_style_bias,
            max_video_size_mb = excluded.max_video_size_mb,
            max_video_duration_sec = excluded.max_video_duration_sec,
            video_keyframe_count = excluded.video_keyframe_count,
            ffmpeg_custom_path = excluded.ffmpeg_custom_path,
            minimize_to_tray_on_close = excluded.minimize_to_tray_on_close,
            global_shortcut = excluded.global_shortcut,
            theme = excluded.theme,
            default_project_id = excluded.default_project_id,
            enable_experimental_cli_bridge = excluded.enable_experimental_cli_bridge,
            default_organize_provider_id = excluded.default_organize_provider_id,
            default_organize_model = excluded.default_organize_model,
            dropzone_enabled = excluded.dropzone_enabled,
            ui_mode = excluded.ui_mode,
            auto_check_updates = excluded.auto_check_updates,
            update_endpoint_url = excluded.update_endpoint_url,
            skipped_update_version = excluded.skipped_update_version,
            last_update_check_at = excluded.last_update_check_at,
            knowledge_ctrl_drag_select = excluded.knowledge_ctrl_drag_select,
            knowledge_shift_range_select = excluded.knowledge_shift_range_select,
            knowledge_quick_trash_visible = excluded.knowledge_quick_trash_visible,
            updated_at = excluded.updated_at",
        params![
            "default",
            updated.image_provider_id,
            updated.image_model,
            updated.video_provider_id,
            updated.video_model,
            style_bias_to_str(updated.default_style_bias),
            i64::from(updated.max_video_size_mb),
            i64::from(updated.max_video_duration_sec),
            i64::from(updated.video_keyframe_count),
            updated.ffmpeg_custom_path,
            i64::from(updated.minimize_to_tray_on_close),
            updated.global_shortcut,
            theme_mode_to_str(updated.theme),
            updated.default_project_id,
            i64::from(updated.enable_experimental_cli_bridge),
            updated.default_organize_provider_id,
            updated.default_organize_model,
            i64::from(updated.dropzone_enabled),
            ui_mode_to_str(updated.ui_mode),
            i64::from(updated.auto_check_updates),
            updated.update_endpoint_url,
            updated.skipped_update_version,
            updated.last_update_check_at,
            i64::from(updated.knowledge_ctrl_drag_select),
            i64::from(updated.knowledge_shift_range_select),
            i64::from(updated.knowledge_quick_trash_visible),
            updated.updated_at,
        ],
    )?;

    Ok(updated)
}

/// Validates a custom update endpoint URL:
/// - External URLs MUST use `https://`.
/// - Local debugging ONLY allows `http://127.0.0.1`, `http://localhost`, or `http://[::1]`.
/// - Strictly rejects `file://`, other `http://`, embedded credentials, control chars, or oversized URLs.
pub fn validate_settings_update_endpoint_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("自定义更新源地址不能为空。"));
    }
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::validation(
            "更新源地址格式无效，不能包含空格、控制字符或超过长度限制。",
        ));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::validation("更新源地址格式无效，请输入合法的 HTTPS 网址。"))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::validation("更新源地址不允许包含内嵌账号或密码。"));
    }

    let host = parsed
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AppError::validation("更新源地址缺少有效主机名。"))?;

    match parsed.scheme() {
        "https" => Ok(parsed.as_str().to_string()),
        "http" => {
            let lower = host.to_ascii_lowercase();
            let is_local_debug =
                lower == "127.0.0.1" || lower == "localhost" || lower == "[::1]" || lower == "::1";
            if is_local_debug {
                Ok(parsed.as_str().to_string())
            } else {
                Err(AppError::validation(
                    "出于安全限制，公网更新源必须使用 https:// 协议（仅本机调试允许 http://127.0.0.1 或 http://localhost）。",
                ))
            }
        }
        _ => Err(AppError::validation(
            "更新源仅支持 https://（或本机调试用 http://127.0.0.1 / http://localhost），已拒绝不安全协议。",
        )),
    }
}

/// Normalizes and validates an optional skipped update SemVer string (strips optional leading `v`).
pub fn normalize_optional_semver(raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    if stripped.len() > 64 || stripped.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::validation("版本号格式无效。"));
    }
    let parsed = Version::parse(stripped)
        .map_err(|_| AppError::validation("版本号不符合语义化版本规范（例如 0.1.1）。"))?;
    Ok(Some(parsed.to_string()))
}

/// Records the latest update check RFC3339 timestamp in `app_settings`.
pub fn record_last_update_check_at(conn: &Connection, checked_at: &str) -> AppResult<()> {
    let trimmed = checked_at.trim();
    let ts = if trimmed.is_empty() {
        now_rfc3339()
    } else {
        trimmed.to_string()
    };
    let now = now_rfc3339();
    conn.execute(
        "UPDATE app_settings SET last_update_check_at = ?1, updated_at = ?2 WHERE id = 'default'",
        params![ts, now],
    )?;
    Ok(())
}

/// Persists or clears the user's skipped update version and returns the updated `AppSettings`.
pub fn set_skipped_update_version(
    conn: &Connection,
    version: Option<&str>,
) -> AppResult<AppSettings> {
    let normalized = normalize_optional_semver(version)?;
    let now = now_rfc3339();
    conn.execute(
        "UPDATE app_settings SET skipped_update_version = ?1, updated_at = ?2 WHERE id = 'default'",
        params![normalized, now],
    )?;
    get_app_settings(conn)
}

fn map_provider_row(row: &Row<'_>) -> rusqlite::Result<ProviderConfig> {
    let id: String = row.get(0)?;
    let name: String = row.get(1)?;
    let kind_raw: String = row.get(2)?;
    let builtin_int: i64 = row.get(3)?;
    let enabled_int: i64 = row.get(4)?;
    let base_url: Option<String> = row.get(5)?;
    let default_model: String = row.get(6)?;
    let models_json: String = row.get(7)?;
    let timeout_int: i64 = row.get(8)?;
    let cli_command: Option<String> = row.get(9)?;
    let cli_args_json: Option<String> = row.get(10)?;
    let extra_headers_json: Option<String> = row.get(11)?;
    let updated_at: String = row.get(12)?;

    let kind = parse_provider_kind(&kind_raw);
    let capabilities = ProviderCapabilities::for_kind(kind);
    let available_models =
        serde_json::from_str::<Vec<String>>(&models_json).unwrap_or_default();
    let cli_args_template = cli_args_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok());
    let extra_headers = extra_headers_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<HashMap<String, String>>(s).ok());

    let (has_api_key, masked_api_key) = match secrets::get_provider_secret_status(&id) {
        Ok(status) => (status.has_api_key, status.masked_api_key),
        Err(err) => {
            tracing::warn!(
                "Failed to read keyring status for provider '{}': {}",
                id,
                sanitize_sensitive_text(&err.to_string())
            );
            (false, None)
        }
    };

    Ok(ProviderConfig {
        id,
        name,
        kind,
        builtin: builtin_int != 0,
        enabled: enabled_int != 0,
        base_url,
        default_model,
        available_models,
        timeout_sec: u32::try_from(timeout_int).unwrap_or(DEFAULT_TIMEOUT_SEC),
        capabilities,
        has_api_key,
        masked_api_key,
        cli_command,
        cli_args_template,
        extra_headers,
        updated_at,
    })
}

/// Lists all built-in and custom providers (built-ins ordered canonically first).
pub fn list_provider_records(conn: &Connection) -> AppResult<Vec<ProviderConfig>> {
    let mut stmt = conn.prepare(
        "SELECT
            id, name, kind, builtin, enabled, base_url, default_model,
            available_models_json, timeout_sec, cli_command,
            cli_args_template_json, extra_headers_json, updated_at
         FROM provider_configs
         ORDER BY
            CASE id
                WHEN 'builtin-mock' THEN 1
                WHEN 'builtin-gemini' THEN 2
                WHEN 'builtin-openai' THEN 3
                WHEN 'builtin-anthropic' THEN 4
                WHEN 'builtin-clipboard' THEN 5
                WHEN 'builtin-cli' THEN 6
                ELSE 100
            END ASC,
            updated_at DESC",
    )?;

    let rows = stmt.query_map([], map_provider_row)?;
    let mut providers = Vec::new();
    for item in rows {
        providers.push(item?);
    }
    Ok(providers)
}

/// Loads a single `ProviderConfig` record by ID (including derived `has_api_key` / `masked_api_key`).
pub fn get_provider_record(conn: &Connection, provider_id: &str) -> AppResult<ProviderConfig> {
    let trimmed = provider_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("Provider 标识不能为空。"));
    }

    let found = conn
        .query_row(
            "SELECT
                id, name, kind, builtin, enabled, base_url, default_model,
                available_models_json, timeout_sec, cli_command,
                cli_args_template_json, extra_headers_json, updated_at
             FROM provider_configs
             WHERE id = ?1",
            params![trimmed],
            map_provider_row,
        )
        .optional()?;

    found.ok_or_else(|| AppError::not_found("未找到指定的 Provider 配置。"))
}

/// Checks whether a provider record exists in SQLite.
pub fn provider_exists(conn: &Connection, provider_id: &str) -> AppResult<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM provider_configs WHERE id = ?1",
        params![provider_id.trim()],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn validate_optional_base_url(raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if val.len() > 512 || val.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::validation("Base URL 格式无效，不能包含空格或控制字符。"));
    }
    let lower = val.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(AppError::validation("Base URL 必须以 http:// 或 https:// 开头。"));
    }
    Ok(Some(val.trim_end_matches('/').to_string()))
}

fn validate_extra_headers(
    headers: Option<&HashMap<String, String>>,
) -> AppResult<Option<HashMap<String, String>>> {
    let Some(map) = headers else {
        return Ok(None);
    };
    if map.is_empty() {
        return Ok(None);
    }
    let mut cleaned = HashMap::new();
    for (k, v) in map {
        let key = k.trim();
        let val = v.trim();
        if key.is_empty() {
            return Err(AppError::validation("自定义请求头名称不能为空。"));
        }
        if key.chars().any(|c| c == '\r' || c == '\n' || c == '\0' || c == ':')
            || val.chars().any(|c| c == '\r' || c == '\n' || c == '\0')
        {
            return Err(AppError::validation("自定义请求头包含非法控制字符。"));
        }
        cleaned.insert(key.to_string(), val.to_string());
    }
    Ok(Some(cleaned))
}

fn normalize_models_list(default_model: &str, models: Option<&[String]>) -> Vec<String> {
    let mut list = Vec::new();
    if let Some(items) = models {
        for raw in items {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && !list.iter().any(|existing: &String| existing == trimmed) {
                list.push(trimmed.to_string());
            }
        }
    }
    if !list.iter().any(|existing| existing == default_model) {
        list.insert(0, default_model.to_string());
    }
    list
}

/// Creates or updates a Provider configuration record (metadata only; no plaintext API key).
pub fn upsert_provider_record(
    conn: &Connection,
    payload: &UpsertProviderPayload,
) -> AppResult<ProviderConfig> {
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::validation("Provider 名称不能为空且不能超过 80 个字符。"));
    }

    let default_model = payload.default_model.trim();
    if default_model.is_empty() || default_model.chars().count() > 128 {
        return Err(AppError::validation("默认模型名称不能为空且不能超过 128 个字符。"));
    }

    let timeout_sec = payload.timeout_sec.unwrap_or(DEFAULT_TIMEOUT_SEC);
    if !(MIN_TIMEOUT_SEC..=MAX_TIMEOUT_SEC).contains(&timeout_sec) {
        return Err(AppError::validation(format!(
            "请求超时时间需在 {MIN_TIMEOUT_SEC} 至 {MAX_TIMEOUT_SEC} 秒之间。"
        )));
    }

    let base_url = validate_optional_base_url(payload.base_url.as_deref())?;
    let extra_headers = validate_extra_headers(payload.extra_headers.as_ref())?;
    let cli_command = payload
        .cli_command
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.chars().any(|c| c == '\r' || c == '\n' || c == '\0') {
                Err(AppError::validation("CLI 可执行路径包含非法字符。"))
            } else {
                Ok(s.to_string())
            }
        })
        .transpose()?;
    let cli_args_template = payload.cli_args_template.as_ref().map(|args| {
        args.iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect::<Vec<_>>()
    });

    let available_models =
        normalize_models_list(default_model, payload.available_models.as_deref());
    let models_json = serde_json::to_string(&available_models)?;
    let cli_args_json = cli_args_template
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let extra_headers_json = extra_headers
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let now = now_rfc3339();

    let requested_id = payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let target_id = if let Some(existing_id) = requested_id {
        let existing_meta: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT builtin, kind, enabled FROM provider_configs WHERE id = ?1",
                params![existing_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        if let Some((builtin_flag, existing_kind_raw, existing_enabled)) = existing_meta {
            let existing_kind = parse_provider_kind(&existing_kind_raw);
            if builtin_flag != 0 && payload.kind != existing_kind {
                return Err(AppError::validation("内置 Provider 的协议类型不可更改。"));
            }
            let enabled = payload.enabled.unwrap_or(existing_enabled != 0);
            let final_kind = if builtin_flag != 0 {
                existing_kind
            } else {
                payload.kind
            };

            conn.execute(
                "UPDATE provider_configs SET
                    name = ?2,
                    kind = ?3,
                    enabled = ?4,
                    base_url = ?5,
                    default_model = ?6,
                    available_models_json = ?7,
                    timeout_sec = ?8,
                    cli_command = ?9,
                    cli_args_template_json = ?10,
                    extra_headers_json = ?11,
                    updated_at = ?12
                 WHERE id = ?1",
                params![
                    existing_id,
                    name,
                    provider_kind_to_str(final_kind),
                    i64::from(enabled),
                    base_url,
                    default_model,
                    models_json,
                    i64::from(timeout_sec),
                    cli_command,
                    cli_args_json,
                    extra_headers_json,
                    now,
                ],
            )?;
            existing_id.to_string()
        } else {
            if existing_id.starts_with("builtin-") {
                return Err(AppError::validation(
                    "自定义 Provider 标识不能使用内置保留前缀 builtin-。",
                ));
            }
            let enabled = payload.enabled.unwrap_or(true);
            conn.execute(
                "INSERT INTO provider_configs (
                    id, name, kind, builtin, enabled, base_url, default_model,
                    available_models_json, timeout_sec, cli_command,
                    cli_args_template_json, extra_headers_json, updated_at
                ) VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    existing_id,
                    name,
                    provider_kind_to_str(payload.kind),
                    i64::from(enabled),
                    base_url,
                    default_model,
                    models_json,
                    i64::from(timeout_sec),
                    cli_command,
                    cli_args_json,
                    extra_headers_json,
                    now,
                ],
            )?;
            existing_id.to_string()
        }
    } else {
        let generated_id = new_id("custom");
        let enabled = payload.enabled.unwrap_or(true);
        conn.execute(
            "INSERT INTO provider_configs (
                id, name, kind, builtin, enabled, base_url, default_model,
                available_models_json, timeout_sec, cli_command,
                cli_args_template_json, extra_headers_json, updated_at
            ) VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                generated_id,
                name,
                provider_kind_to_str(payload.kind),
                i64::from(enabled),
                base_url,
                default_model,
                models_json,
                i64::from(timeout_sec),
                cli_command,
                cli_args_json,
                extra_headers_json,
                now,
            ],
        )?;
        generated_id
    };

    get_provider_record(conn, &target_id)
}

/// Deletes a custom Provider (rejects built-in providers) and resets any dangling settings slots.
pub fn delete_provider_record(conn: &Connection, provider_id: &str) -> AppResult<()> {
    let trimmed = provider_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("Provider 标识不能为空。"));
    }

    let builtin_opt: Option<i64> = conn
        .query_row(
            "SELECT builtin FROM provider_configs WHERE id = ?1",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()?;

    let Some(builtin_flag) = builtin_opt else {
        return Err(AppError::not_found("未找到指定的 Provider 配置。"));
    };

    if builtin_flag != 0 {
        return Err(AppError::validation(
            "内置 Provider 受系统保护不可删除，您可以在设置中将其关闭。",
        ));
    }

    let now = now_rfc3339();
    conn.execute_batch("SAVEPOINT origicue_del_provider;")?;
    let tx_res = (|| -> AppResult<()> {
        conn.execute(
            "UPDATE app_settings
             SET image_provider_id = ?2, image_model = 'mock-v1', updated_at = ?3
             WHERE id = 'default' AND image_provider_id = ?1",
            params![trimmed, PROVIDER_ID_MOCK, now],
        )?;
        conn.execute(
            "UPDATE app_settings
             SET video_provider_id = ?2, video_model = 'mock-v1', updated_at = ?3
             WHERE id = 'default' AND video_provider_id = ?1",
            params![trimmed, PROVIDER_ID_MOCK, now],
        )?;
        conn.execute(
            "UPDATE app_settings
             SET default_organize_provider_id = ?2, default_organize_model = 'mock-v1', updated_at = ?3
             WHERE id = 'default' AND default_organize_provider_id = ?1",
            params![trimmed, PROVIDER_ID_MOCK, now],
        )?;
        conn.execute("DELETE FROM provider_configs WHERE id = ?1", params![trimmed])?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_del_provider;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_del_provider; RELEASE SAVEPOINT origicue_del_provider;",
            );
            return Err(err);
        }
    }

    if let Err(err) = secrets::clear_provider_api_key(trimmed) {
        tracing::warn!(
            "Failed to clear keyring entry after deleting provider '{}': {}",
            trimmed,
            sanitize_sensitive_text(&err.to_string())
        );
    }

    Ok(())
}

/// Touches `updated_at` for an existing provider record.
pub fn touch_provider_updated_at(conn: &Connection, provider_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE provider_configs SET updated_at = ?2 WHERE id = ?1",
        params![provider_id.trim(), now_rfc3339()],
    )?;
    Ok(())
}
