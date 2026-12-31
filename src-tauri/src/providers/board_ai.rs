//! Manually-triggered AI Board Schema & Series Map Generation orchestrator.
//! Strictly never runs automatically in the background; `ai_generate_board_schema` and
//! `ai_generate_board_map` return preview DTOs only without mutating SQLite.
//! Owned by `rust-providers`.

use std::time::Instant;

use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{
    AiGenerateBoardMapOutcome, AiGenerateBoardMapRequest, AiGenerateBoardSchemaOutcome,
    AiGenerateBoardSchemaRequest, AppSettings, ApplyGeneratedBoardMapPayload, BoardAiProgressEvent,
    BoardAiProgressStage, BoardAiTargetKind, BoardChangeReason, BoardChangedEvent, BoardMapDetail,
    ListBoardItemsQuery, ProviderConfig, ProviderKind, EVENT_BOARD_AI_PROGRESS,
    EVENT_BOARD_CHANGED,
};
use crate::providers::parser::enrich_map_draft_existing_item_hints;
use crate::providers::traits::{
    ProviderBoardMapInput, ProviderBoardSchemaInput, ProviderCallContext, ReverseProvider,
};
use crate::providers::{
    create_provider_adapter, load_provider_api_key, CancellationCleanupGuard,
};
use crate::state::AppState;

const MAX_EXISTING_ITEMS_FOR_DEDUP: u32 = 200;

fn emit_board_ai_progress(
    app: Option<&AppHandle>,
    request_id: &str,
    target: BoardAiTargetKind,
    stage: BoardAiProgressStage,
    progress: u8,
    message: impl Into<String>,
) {
    let Some(handle) = app else {
        return;
    };
    let event = BoardAiProgressEvent {
        request_id: request_id.to_string(),
        target,
        stage,
        progress: progress.min(100),
        message: message.into(),
    };
    let _ = handle.emit(EVENT_BOARD_AI_PROGRESS, event);
}

fn emit_board_changed(
    app: Option<&AppHandle>,
    reason: BoardChangeReason,
    board_id: String,
    item_ids: Vec<String>,
    map_id: Option<String>,
) {
    let Some(handle) = app else {
        return;
    };
    let event = BoardChangedEvent {
        reason,
        board_id,
        item_ids,
        map_id,
    };
    let _ = handle.emit(EVENT_BOARD_CHANGED, event);
}

fn resolve_board_ai_provider_and_model(
    state: &AppState,
    settings: &AppSettings,
    requested_provider_id: Option<&str>,
    requested_model: Option<&str>,
) -> AppResult<(ProviderConfig, String, Box<dyn ReverseProvider>)> {
    let provider_id = requested_provider_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(settings.default_organize_provider_id.as_str());

    let config = state.with_db(|conn| crate::db::get_provider_record(conn, provider_id))?;

    if config.kind == ProviderKind::CliBridge && !settings.enable_experimental_cli_bridge {
        return Err(AppError::feature_disabled(
            "本地 CLI 桥接属于实验性功能，默认已关闭。请先在「设置」中阅读并确认合规说明后手动启用。",
        ));
    }

    if !config.enabled {
        return Err(AppError::provider_not_configured(format!(
            "所选 Provider「{}」当前未启用，请前往「设置」开启或切换其他 Provider。",
            config.name
        )));
    }

    let adapter = create_provider_adapter(config.kind);

    let settings_model = if provider_id == settings.default_organize_provider_id {
        Some(settings.default_organize_model.as_str())
    } else {
        None
    };

    let model = requested_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| settings_model.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(config.default_model.trim())
        .to_string();

    Ok((config, model, adapter))
}

/// Manually generates a `GeneratedBoardSchema` preview from a user's natural-language description.
/// Pure preview — never writes to SQLite.
pub async fn execute_generate_board_schema(
    app: Option<&AppHandle>,
    state: &AppState,
    request: AiGenerateBoardSchemaRequest,
) -> AppResult<AiGenerateBoardSchemaOutcome> {
    let started = Instant::now();
    let prompt = request.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err(AppError::validation(
            "请输入想要记录的主题或需求描述，再生成 DIY 面板结构。",
        ));
    }

    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("board-schema-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let settings = state.with_db(crate::db::get_app_settings)?;
    let (config, model, adapter) = resolve_board_ai_provider_and_model(
        state,
        &settings,
        request.provider_id.as_deref(),
        request.model.as_deref(),
    )?;

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Schema,
        BoardAiProgressStage::Preparing,
        10,
        format!("正在准备面板结构生成任务（{} / {}）...", config.name, model),
    );

    if cancel.is_cancelled() {
        emit_board_ai_progress(
            app,
            &request_id,
            BoardAiTargetKind::Schema,
            BoardAiProgressStage::Cancelled,
            0,
            "面板结构生成已取消。",
        );
        return Err(AppError::cancelled());
    }

    let api_key = load_provider_api_key(&config)?;
    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Schema,
        BoardAiProgressStage::CallingProvider,
        45,
        format!("正在调用 {} ({}) 设计自定义字段与示例条目...", config.name, model),
    );

    let input = ProviderBoardSchemaInput {
        request_id: request_id.clone(),
        prompt,
        model: model.clone(),
    };

    let output = match adapter.generate_board_schema(&ctx, &input).await {
        Ok(res) => res,
        Err(err) => {
            let stage = if err.code == ErrorCode::Cancelled {
                BoardAiProgressStage::Cancelled
            } else {
                BoardAiProgressStage::Failed
            };
            emit_board_ai_progress(
                app,
                &request_id,
                BoardAiTargetKind::Schema,
                stage,
                0,
                err.message.clone(),
            );
            return Err(err);
        }
    };

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Schema,
        BoardAiProgressStage::ParsingOutput,
        85,
        "已完成结构化校验，正在整理面板预览...",
    );

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Schema,
        BoardAiProgressStage::Completed,
        100,
        format!(
            "面板结构「{}」已生成（共 {} 个字段），请确认后创建。",
            output.schema.name,
            output.schema.fields.len()
        ),
    );

    Ok(AiGenerateBoardSchemaOutcome {
        request_id,
        schema: output.schema,
        provider_id: config.id,
        provider_kind: config.kind,
        model_used: output.model_used,
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: output.notice,
    })
}

/// Manually generates a `GeneratedBoardMapDraft` preview for an existing board.
/// Reads existing items to populate `existing_item_id` deduplication hints; never writes to SQLite.
pub async fn execute_generate_board_map(
    app: Option<&AppHandle>,
    state: &AppState,
    request: AiGenerateBoardMapRequest,
) -> AppResult<AiGenerateBoardMapOutcome> {
    let started = Instant::now();
    let board_id = request.board_id.trim().to_string();
    if board_id.is_empty() {
        return Err(AppError::validation("缺少目标 DIY 面板 ID。"));
    }
    let prompt = request.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err(AppError::validation(
            "请输入系列名称或导图规划要求，再生成系列导图骨架。",
        ));
    }

    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("board-map-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let (settings, board, all_existing_items) = state.with_db(|conn| {
        let settings = crate::db::get_app_settings(conn)?;
        let board = crate::db::get_board(conn, state, &board_id)?;
        let query = ListBoardItemsQuery {
            board_id: board_id.clone(),
            limit: Some(MAX_EXISTING_ITEMS_FOR_DEDUP),
            ..Default::default()
        };
        let items = crate::db::list_board_items(conn, state, &query)?.items;
        Ok((settings, board, items))
    })?;

    let (config, model, adapter) = resolve_board_ai_provider_and_model(
        state,
        &settings,
        request.provider_id.as_deref(),
        request.model.as_deref(),
    )?;

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Map,
        BoardAiProgressStage::Preparing,
        10,
        format!(
            "正在准备「{}」的系列导图生成任务（{} / {}）...",
            board.summary.name, config.name, model
        ),
    );

    if cancel.is_cancelled() {
        emit_board_ai_progress(
            app,
            &request_id,
            BoardAiTargetKind::Map,
            BoardAiProgressStage::Cancelled,
            0,
            "系列导图生成已取消。",
        );
        return Err(AppError::cancelled());
    }

    let api_key = load_provider_api_key(&config)?;
    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Map,
        BoardAiProgressStage::CallingProvider,
        45,
        format!("正在调用 {} ({}) 规划分组、作品节点与关系连线...", config.name, model),
    );

    let prompt_existing_items = if request.include_existing_items.unwrap_or(true) {
        all_existing_items.clone()
    } else {
        Vec::new()
    };

    let input = ProviderBoardMapInput {
        request_id: request_id.clone(),
        board,
        existing_items: prompt_existing_items,
        prompt,
        model: model.clone(),
    };

    let output = match adapter.generate_board_map(&ctx, &input).await {
        Ok(res) => res,
        Err(err) => {
            let stage = if err.code == ErrorCode::Cancelled {
                BoardAiProgressStage::Cancelled
            } else {
                BoardAiProgressStage::Failed
            };
            emit_board_ai_progress(
                app,
                &request_id,
                BoardAiTargetKind::Map,
                stage,
                0,
                err.message.clone(),
            );
            return Err(err);
        }
    };

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Map,
        BoardAiProgressStage::ParsingOutput,
        85,
        "正在核对同名已有条目并校验连线完整性...",
    );

    let mut draft = output.draft;
    enrich_map_draft_existing_item_hints(&mut draft, &all_existing_items);

    let reused_count = draft
        .items
        .iter()
        .filter(|i| i.existing_item_id.is_some())
        .count();

    emit_board_ai_progress(
        app,
        &request_id,
        BoardAiTargetKind::Map,
        BoardAiProgressStage::Completed,
        100,
        if reused_count > 0 {
            format!(
                "系列导图「{}」预览已就绪（{} 个节点，识别 {} 个可复用已有条目）。",
                draft.name,
                draft.items.len(),
                reused_count
            )
        } else {
            format!(
                "系列导图「{}」预览已就绪（{} 个条目、{} 条关系连线）。",
                draft.name,
                draft.items.len(),
                draft.edges.len()
            )
        },
    );

    Ok(AiGenerateBoardMapOutcome {
        request_id,
        board_id,
        draft,
        provider_id: config.id,
        provider_kind: config.kind,
        model_used: output.model_used,
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        notice: output.notice,
    })
}

/// Applies a user-confirmed `GeneratedBoardMapDraft` transactionally via `crate::db::apply_generated_board_map`
/// and broadcasts `origicue://board-changed` (`MapApplied`).
pub fn execute_apply_generated_board_map(
    app: Option<&AppHandle>,
    state: &AppState,
    payload: ApplyGeneratedBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    if payload.board_id.trim().is_empty() {
        return Err(AppError::validation("缺少目标 DIY 面板 ID。"));
    }
    if payload.draft.groups.is_empty()
        && payload.draft.items.is_empty()
        && payload.draft.notes.is_empty()
    {
        return Err(AppError::validation(
            "导图草稿为空，至少需要包含一个分组、条目或备注节点。",
        ));
    }

    let detail = state.with_db(|conn| crate::db::apply_generated_board_map(conn, state, &payload))?;

    let item_ids: Vec<String> = detail.items_by_id.keys().cloned().collect();
    emit_board_changed(
        app,
        BoardChangeReason::MapApplied,
        detail.map.board_id.clone(),
        item_ids,
        Some(detail.map.id.clone()),
    );

    Ok(detail)
}
