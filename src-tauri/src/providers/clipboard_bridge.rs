//! Manual Clipboard Bridge provider (`clipboard_bridge`).
//! Compliant workflow that lets users leverage any AI client they already subscribe to:
//! 1. Generates a self-contained prompt + strict JSON schema package and locates the local image/contact-sheet.
//! 2. Copies the instruction package to the Windows clipboard (optional).
//! 3. Parses the user's pasted or clipboard-captured AI reply back into a structured `ReverseResult`
//!    with tolerant JSON extraction and full raw-text preservation on parse failure.

use std::time::Instant;

use tauri::{AppHandle, Emitter};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::{AppError, AppResult};
use crate::models::{
    BoardAiTargetKind, ClipboardBoardAiPackage, ClipboardBoardAiParsePayload,
    ClipboardBoardAiParseResult, ClipboardBoardAiPreparePayload, ClipboardBridgePackage,
    ClipboardBridgeParsePayload, ClipboardBridgePreparePayload, ClipboardOrganizePackage,
    ClipboardOrganizeParsePayload, ClipboardOrganizePreparePayload, KnowledgeChangeReason,
    KnowledgeChangedEvent, ListBoardItemsQuery, MediaKind, OrganizeItemOutcome, PromptSourceType,
    ProviderKind, ProviderModelListResult, ProviderTestResult, ReverseResult,
    EVENT_KNOWLEDGE_CHANGED, PROVIDER_ID_CLIPBOARD,
};
use crate::prompts::{
    build_clipboard_board_ai_instructions, build_clipboard_board_map_prompt,
    build_clipboard_board_schema_prompt, build_clipboard_bridge_instructions,
    build_clipboard_bridge_prompt, build_clipboard_organize_instructions,
    build_clipboard_organize_prompt,
};
use crate::providers::parser::{
    parse_board_map_output, parse_board_schema_output, parse_organize_output, parse_reverse_output,
};
use crate::providers::traits::{
    BoxFuture, ProviderBoardMapInput, ProviderBoardMapOutput, ProviderBoardSchemaInput,
    ProviderBoardSchemaOutput, ProviderCallContext, ProviderOrganizeInput, ProviderOrganizeOutput,
    ProviderRawOutput, ProviderReverseInput, ReverseProvider,
};
use crate::state::AppState;

pub const CLIPBOARD_BRIDGE_MODEL: &str = "manual-clipboard";

#[derive(Debug, Default, Clone)]
pub struct ClipboardBridgeProvider;

impl ClipboardBridgeProvider {
    pub fn new() -> Self {
        Self
    }
}

/// Builds a copy-ready reverse prompt package for an imported image or video (contact sheet),
/// optionally writing the prompt text to the system clipboard.
pub fn prepare_clipboard_package(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardBridgePreparePayload,
) -> AppResult<ClipboardBridgePackage> {
    let contact_sheet_rel = payload
        .contact_sheet_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let has_contact_sheet = payload.media_kind == MediaKind::Video && contact_sheet_rel.is_some();
    let target_rel_path = if has_contact_sheet {
        contact_sheet_rel.unwrap_or(&payload.media_path)
    } else {
        payload.media_path.as_str()
    };

    let media_abs_path = crate::storage::resolve_media_path(state, target_rel_path)?;
    if !media_abs_path.exists() {
        return Err(AppError::not_found(
            "未找到关联的本地媒体或关键帧拼图文件，请重新导入后再试。",
        ));
    }

    let prompt_text = build_clipboard_bridge_prompt(
        payload.media_kind,
        payload.style_bias,
        payload.notes.as_deref(),
        has_contact_sheet,
        0,
    );
    let instructions = build_clipboard_bridge_instructions(payload.media_kind, has_contact_sheet);

    let should_copy = payload.copy_to_clipboard.unwrap_or(true);
    let mut copied_to_clipboard = false;

    if should_copy {
        if let Some(handle) = app {
            handle
                .clipboard()
                .write_text(prompt_text.clone())
                .map_err(|err| {
                    AppError::clipboard("写入系统剪贴板失败，请稍后重试或手动复制指令文本。")
                        .with_details(err.to_string())
                })?;
            copied_to_clipboard = true;
        }
    }

    Ok(ClipboardBridgePackage {
        prompt_text,
        media_absolute_path: media_abs_path.to_string_lossy().to_string(),
        copied_to_clipboard,
        instructions,
    })
}

/// Parses a user-pasted (or clipboard-read) external AI response into a complete `ReverseResult`.
/// On parse failure, returns `ErrorCode::ProviderResponseInvalid` with `raw_output` intact for editing/retry.
pub fn parse_clipboard_response(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardBridgeParsePayload,
) -> AppResult<ReverseResult> {
    let started = Instant::now();

    let raw_text = match payload
        .raw_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(text) => text.to_string(),
        None => {
            let handle = app.ok_or_else(|| {
                AppError::clipboard("未提供待解析文本且当前环境无法读取系统剪贴板。")
            })?;
            let clip_text = handle.clipboard().read_text().map_err(|err| {
                AppError::clipboard("读取系统剪贴板文本失败，请手动粘贴 AI 回复到输入框。")
                    .with_details(err.to_string())
            })?;
            let trimmed = clip_text.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::clipboard(
                    "系统剪贴板为空，请先复制 AI 返回的 JSON 回复后再试。",
                ));
            }
            trimmed
        }
    };

    let parsed = parse_reverse_output(&raw_text)?;

    // Inspect media metadata if available, falling back cleanly to path resolution
    let (
        media_absolute_path,
        thumbnail_path,
        thumbnail_absolute_path,
        duration_sec,
        width,
        height,
    ) = match crate::media::inspect_media_internal(state, &payload.media_path) {
        Ok(info) => (
            info.absolute_path,
            info.thumbnail_relative_path,
            info.thumbnail_absolute_path,
            info.duration_sec,
            info.width,
            info.height,
        ),
        Err(_) => {
            let abs = crate::storage::resolve_media_path(state, &payload.media_path)?;
            let abs_str = abs.to_string_lossy().to_string();
            let (thumb_rel, thumb_abs) = if payload.media_kind == MediaKind::Image {
                (Some(payload.media_path.clone()), Some(abs_str.clone()))
            } else {
                (None, None)
            };
            (abs_str, thumb_rel, thumb_abs, None, None, None)
        }
    };

    let provider_id = payload
        .provider_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(PROVIDER_ID_CLIPBOARD)
        .to_string();

    Ok(ReverseResult {
        request_id: format!("clip-{}", uuid::Uuid::new_v4().simple()),
        title: parsed.title,
        modality: payload.media_kind,
        source_type: match payload.media_kind {
            MediaKind::Image => PromptSourceType::ReverseImage,
            MediaKind::Video => PromptSourceType::ReverseVideo,
        },
        target_model: parsed.target_model,
        style_bias: payload.style_bias,
        prompt_en: parsed.prompt_en,
        prompt_zh: parsed.prompt_zh,
        negative_prompt: parsed.negative_prompt,
        structured_tags: parsed.structured_tags,
        target_presets: parsed.target_presets,
        tags: parsed.tags,
        media_path: payload.media_path.clone(),
        media_absolute_path,
        thumbnail_path,
        thumbnail_absolute_path,
        keyframe_paths: Vec::new(),
        duration_sec,
        width,
        height,
        provider_id,
        provider_kind: ProviderKind::ClipboardBridge,
        model_used: CLIPBOARD_BRIDGE_MODEL.to_string(),
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: Some("已通过剪贴板桥接成功解析外部 AI 返回的结构化反推结果。".to_string()),
    })
}

/// Builds a copy-ready clipboard organization prompt package for a knowledge item,
/// optionally writing the prompt text to the Windows clipboard.
pub fn prepare_clipboard_organize(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardOrganizePreparePayload,
) -> AppResult<ClipboardOrganizePackage> {
    let (item, categories, tags) = state.with_db(|conn| {
        let item = crate::db::get_knowledge_item(conn, state, &payload.item_id)?;
        let categories = crate::db::list_knowledge_categories(conn)?;
        let tags = crate::db::list_knowledge_tags(conn, None)?;
        Ok((item, categories, tags))
    })?;

    let category_names: Vec<String> = categories.into_iter().map(|c| c.name).collect();
    let tag_names: Vec<String> = tags.into_iter().map(|t| t.name).collect();

    let prompt_text = build_clipboard_organize_prompt(
        &item,
        &category_names,
        &tag_names,
        payload.instruction.as_deref(),
    );
    let has_images = item.media.iter().any(|m| m.media_type == MediaKind::Image);
    let instructions = build_clipboard_organize_instructions(has_images);

    let should_copy = payload.copy_to_clipboard.unwrap_or(true);
    let mut copied_to_clipboard = false;
    if should_copy {
        if let Some(handle) = app {
            handle
                .clipboard()
                .write_text(prompt_text.clone())
                .map_err(|err| {
                    AppError::clipboard("写入系统剪贴板失败，请稍后重试或手动复制整理指令。")
                        .with_details(err.to_string())
                })?;
            copied_to_clipboard = true;
        }
    }

    Ok(ClipboardOrganizePackage {
        item_id: item.id,
        prompt_text,
        copied_to_clipboard,
        instructions,
    })
}

/// Parses an externally generated JSON organize reply (from input or clipboard), preserves any
/// existing user-authored non-empty title, saves a pre-organize undo snapshot, applies to SQLite,
/// and broadcasts `origicue://knowledge-changed`.
pub fn parse_clipboard_organize(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardOrganizeParsePayload,
) -> AppResult<OrganizeItemOutcome> {
    let started = Instant::now();

    let raw_text = match payload
        .raw_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(text) => text.to_string(),
        None => {
            let handle = app.ok_or_else(|| {
                AppError::clipboard("未提供待解析文本且当前环境无法读取系统剪贴板。")
            })?;
            let clip_text = handle.clipboard().read_text().map_err(|err| {
                AppError::clipboard("读取系统剪贴板文本失败，请手动粘贴 AI 回复到输入框。")
                    .with_details(err.to_string())
            })?;
            let trimmed = clip_text.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::clipboard(
                    "系统剪贴板为空，请先复制 AI 返回的整理 JSON 回复后再试。",
                ));
            }
            trimmed
        }
    };

    let (item, categories, tags) = state.with_db(|conn| {
        let item = crate::db::get_knowledge_item(conn, state, &payload.item_id)?;
        let categories = crate::db::list_knowledge_categories(conn)?;
        let tags = crate::db::list_knowledge_tags(conn, None)?;
        Ok((item, categories, tags))
    })?;

    let category_names: Vec<String> = categories.into_iter().map(|c| c.name).collect();
    let tag_names: Vec<String> = tags.into_iter().map(|t| t.name).collect();

    let mut organize_result =
        parse_organize_output(&raw_text, &category_names, &tag_names, item.kind)?;

    // Protect user-authored non-empty title unless caller explicitly sets `overwrite_title = true`
    let preserve_existing_title = !payload.overwrite_title.unwrap_or(false);
    if preserve_existing_title && !item.title.trim().is_empty() {
        organize_result.title = item.title.clone();
    }

    let organized_by = format!("剪贴板人工桥接 / {CLIPBOARD_BRIDGE_MODEL}");
    let updated_item = state.with_db(|conn| {
        crate::db::apply_knowledge_organize_result_with_meta(
            conn,
            state,
            &payload.item_id,
            &organize_result,
            preserve_existing_title,
            Some(organized_by.as_str()),
        )
    })?;

    if let Some(handle) = app {
        let _ = handle.emit(
            EVENT_KNOWLEDGE_CHANGED,
            KnowledgeChangedEvent {
                reason: KnowledgeChangeReason::Organized,
                item_ids: vec![updated_item.id.clone()],
            },
        );
    }

    let provider_id = payload
        .provider_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(PROVIDER_ID_CLIPBOARD)
        .to_string();

    Ok(OrganizeItemOutcome {
        request_id: format!("clip-org-{}", uuid::Uuid::new_v4().simple()),
        item: updated_item,
        organize_result,
        provider_id,
        provider_kind: ProviderKind::ClipboardBridge,
        model_used: CLIPBOARD_BRIDGE_MODEL.to_string(),
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: Some("已通过剪贴板桥接完成整理并保存撤销快照。".to_string()),
    })
}

/// Builds a copy-ready Clipboard Bridge prompt package for DIY Board Schema or Series Map generation,
/// optionally writing the prompt text to the system clipboard.
pub fn prepare_clipboard_board_ai(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardBoardAiPreparePayload,
) -> AppResult<ClipboardBoardAiPackage> {
    let prompt = payload.prompt.trim();
    if prompt.is_empty() {
        return Err(AppError::validation(
            "请输入需求描述后再生成剪贴板桥接指令。",
        ));
    }

    let prompt_text = match payload.target {
        BoardAiTargetKind::Schema => build_clipboard_board_schema_prompt(prompt),
        BoardAiTargetKind::Map => {
            let board_id = payload
                .board_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::validation("生成系列导图剪贴板指令时必须指定目标面板 ID。")
                })?;

            let (board, existing_items) = state.with_db(|conn| {
                let board = crate::db::get_board(conn, state, board_id)?;
                let query = ListBoardItemsQuery {
                    board_id: board_id.to_string(),
                    limit: Some(200),
                    ..Default::default()
                };
                let items = crate::db::list_board_items(conn, state, &query)?.items;
                Ok((board, items))
            })?;

            build_clipboard_board_map_prompt(&board, &existing_items, prompt)
        }
    };

    let instructions = build_clipboard_board_ai_instructions(payload.target);
    let should_copy = payload.copy_to_clipboard.unwrap_or(true);
    let mut copied_to_clipboard = false;
    if should_copy {
        if let Some(handle) = app {
            handle
                .clipboard()
                .write_text(prompt_text.clone())
                .map_err(|err| {
                    AppError::clipboard("写入系统剪贴板失败，请稍后重试或手动复制指令文本。")
                        .with_details(err.to_string())
                })?;
            copied_to_clipboard = true;
        }
    }

    Ok(ClipboardBoardAiPackage {
        target: payload.target,
        prompt_text,
        copied_to_clipboard,
        instructions,
    })
}

/// Parses an externally generated JSON reply (from input or system clipboard) into either a
/// `GeneratedBoardSchema` or `GeneratedBoardMapDraft` preview (never writes directly to SQLite).
/// On parse failure, returns `ErrorCode::ProviderResponseInvalid` with `raw_output` preserved.
pub fn parse_clipboard_board_ai(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: &ClipboardBoardAiParsePayload,
) -> AppResult<ClipboardBoardAiParseResult> {
    let raw_text = match payload
        .raw_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(text) => text.to_string(),
        None => {
            let handle = app.ok_or_else(|| {
                AppError::clipboard("未提供待解析文本且当前环境无法读取系统剪贴板。")
            })?;
            let clip_text = handle.clipboard().read_text().map_err(|err| {
                AppError::clipboard("读取系统剪贴板文本失败，请手动粘贴 AI 回复到输入框。")
                    .with_details(err.to_string())
            })?;
            let trimmed = clip_text.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::clipboard(
                    "系统剪贴板为空，请先复制 AI 返回的 JSON 回复后再试。",
                ));
            }
            trimmed
        }
    };

    match payload.target {
        BoardAiTargetKind::Schema => {
            let schema = parse_board_schema_output(&raw_text)?;
            Ok(ClipboardBoardAiParseResult {
                target: BoardAiTargetKind::Schema,
                schema: Some(schema),
                map_draft: None,
                notice: Some("已通过剪贴板桥接解析出面板结构，请预览确认后创建面板。".to_string()),
            })
        }
        BoardAiTargetKind::Map => {
            let (board_fields, existing_items) = match payload
                .board_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(board_id) => state.with_db(|conn| {
                    let board = crate::db::get_board(conn, state, board_id)?;
                    let query = ListBoardItemsQuery {
                        board_id: board_id.to_string(),
                        limit: Some(200),
                        ..Default::default()
                    };
                    let items = crate::db::list_board_items(conn, state, &query)?.items;
                    Ok((board.summary.fields, items))
                })?,
                None => (Vec::new(), Vec::new()),
            };

            let draft = parse_board_map_output(&raw_text, &existing_items, &board_fields)?;
            let reused_count = draft
                .items
                .iter()
                .filter(|item| item.existing_item_id.is_some())
                .count();
            let notice = if reused_count > 0 {
                format!(
                    "已通过剪贴板桥接解析出系列导图骨架（自动识别到 {} 个可复用已有条目），请预览确认后应用到画布。",
                    reused_count
                )
            } else {
                "已通过剪贴板桥接解析出系列导图骨架，请预览确认后应用到画布。".to_string()
            };

            Ok(ClipboardBoardAiParseResult {
                target: BoardAiTargetKind::Map,
                schema: None,
                map_draft: Some(draft),
                notice: Some(notice),
            })
        }
    }
}

impl ReverseProvider for ClipboardBridgeProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::ClipboardBridge
    }

    fn reverse<'a>(
        &'a self,
        _ctx: &'a ProviderCallContext,
        _input: &'a ProviderReverseInput,
    ) -> BoxFuture<'a, AppResult<ProviderRawOutput>> {
        Box::pin(async move {
            Err(AppError::validation(
                "剪贴板桥接模式需要人工在外部 AI 客户端粘贴指令并复制回复，请使用「复制反推指令」与「粘贴回复并解析」流程。",
            ))
        })
    }

    fn organize<'a>(
        &'a self,
        _ctx: &'a ProviderCallContext,
        _input: &'a ProviderOrganizeInput,
    ) -> BoxFuture<'a, AppResult<ProviderOrganizeOutput>> {
        Box::pin(async move {
            Err(AppError::validation(
                "剪贴板桥接整理模式需要人工在外部 AI 客户端粘贴指令并复制回复，请使用「复制整理指令」与「粘贴回复并应用」流程。",
            ))
        })
    }

    fn generate_board_schema<'a>(
        &'a self,
        _ctx: &'a ProviderCallContext,
        _input: &'a ProviderBoardSchemaInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardSchemaOutput>> {
        Box::pin(async move {
            Err(AppError::validation(
                "剪贴板桥接模式需要人工在外部 AI 客户端粘贴指令并复制回复，请点击「复制剪贴板指令」并在获得回复后点击「粘贴并解析预览」。",
            ))
        })
    }

    fn generate_board_map<'a>(
        &'a self,
        _ctx: &'a ProviderCallContext,
        _input: &'a ProviderBoardMapInput,
    ) -> BoxFuture<'a, AppResult<ProviderBoardMapOutput>> {
        Box::pin(async move {
            Err(AppError::validation(
                "剪贴板桥接模式需要人工在外部 AI 客户端粘贴导图指令并复制回复，请点击「复制剪贴板指令」并在获得回复后点击「粘贴并解析预览」。",
            ))
        })
    }

    fn test_connection<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
        model_override: Option<&'a str>,
    ) -> BoxFuture<'a, AppResult<ProviderTestResult>> {
        Box::pin(async move {
            let started = Instant::now();
            let model = model_override
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(CLIPBOARD_BRIDGE_MODEL)
                .to_string();

            Ok(ProviderTestResult {
                provider_id: ctx.config.id.clone(),
                provider_kind: ProviderKind::ClipboardBridge,
                model,
                ok: true,
                latency_ms: started.elapsed().as_millis().max(1) as u64,
                message: "剪贴板桥接模式就绪（无需 API Key，支持任意外部 AI 客户端）。".to_string(),
                details: Some(
                    "通过「生成反推指令 → 外部 AI 回复 → 容错 JSON 解析」完成合规人工桥接。"
                        .to_string(),
                ),
            })
        })
    }

    fn list_models<'a>(
        &'a self,
        ctx: &'a ProviderCallContext,
    ) -> BoxFuture<'a, AppResult<ProviderModelListResult>> {
        Box::pin(async move {
            Ok(ProviderModelListResult {
                provider_id: ctx.config.id.clone(),
                models: vec![CLIPBOARD_BRIDGE_MODEL.to_string()],
                from_remote: false,
                notice: Some("剪贴板桥接模式无需选择远端模型，可将指令粘贴至任意 AI 工具。".to_string()),
            })
        })
    }
}
