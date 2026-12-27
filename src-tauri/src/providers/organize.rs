//! Manually-triggered AI knowledge organization orchestrator (single, batch, and undo).
//! Strictly never runs automatically in the background; every call originates from an explicit user action.

use std::time::Instant;

use tauri::{AppHandle, Emitter};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::{
    AppSettings, BatchOrganizeItemFailure, BatchOrganizeKnowledgeRequest, BatchOrganizeResult,
    KnowledgeChangeReason, KnowledgeChangedEvent, KnowledgeItem, KnowledgeQuery, MediaKind,
    OrganizeItemOutcome, OrganizeKnowledgeRequest, OrganizeProgressEvent, OrganizeProgressStage,
    ProviderConfig, ProviderKind, EVENT_KNOWLEDGE_CHANGED, EVENT_ORGANIZE_PROGRESS,
};
use crate::providers::parser::resolve_existing_category_name;
use crate::providers::traits::{
    ProviderCallContext, ProviderMediaAsset, ProviderOrganizeInput, ReverseProvider,
};
use crate::providers::{
    build_asset_from_relative, create_provider_adapter, load_provider_api_key,
    send_completion_notification, CancellationCleanupGuard,
};
use crate::state::{AppState, CancelToken};

const MAX_ORGANIZE_IMAGES: usize = 4;
const MAX_BATCH_INBOX_ITEMS: u32 = 200;

#[allow(clippy::too_many_arguments)]
fn emit_organize_progress(
    app: Option<&AppHandle>,
    request_id: &str,
    item_id: Option<&str>,
    stage: OrganizeProgressStage,
    progress: u8,
    completed_count: u32,
    total_count: u32,
    message: impl Into<String>,
) {
    let Some(handle) = app else {
        return;
    };
    let event = OrganizeProgressEvent {
        request_id: request_id.to_string(),
        item_id: item_id.map(ToString::to_string),
        stage,
        progress: progress.min(100),
        completed_count,
        total_count,
        message: message.into(),
    };
    let _ = handle.emit(EVENT_ORGANIZE_PROGRESS, event);
}

fn emit_knowledge_changed(
    app: Option<&AppHandle>,
    reason: KnowledgeChangeReason,
    item_ids: Vec<String>,
) {
    let Some(handle) = app else {
        return;
    };
    let event = KnowledgeChangedEvent { reason, item_ids };
    let _ = handle.emit(EVENT_KNOWLEDGE_CHANGED, event);
}

fn resolve_organize_provider_and_model(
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
            "所选整理 Provider「{}」当前未启用，请前往「设置」开启或切换其他 Provider。",
            config.name
        )));
    }

    let adapter = create_provider_adapter(config.kind);
    if !adapter.capabilities().supports_organize {
        return Err(AppError::feature_disabled(format!(
            "所选 Provider「{}」当前不支持自动知识整理，请切换内置 Mock、Gemini、OpenAI 兼容、Claude 或剪贴板桥接模式。",
            config.name
        )));
    }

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

fn collect_organize_image_assets(
    state: &AppState,
    item: &KnowledgeItem,
    supports_image: bool,
) -> Vec<ProviderMediaAsset> {
    if !supports_image {
        return Vec::new();
    }

    let mut assets: Vec<ProviderMediaAsset> = Vec::new();
    for media in &item.media {
        if media.media_type != MediaKind::Image {
            continue;
        }
        if assets.len() >= MAX_ORGANIZE_IMAGES {
            break;
        }
        if let Ok(asset) = build_asset_from_relative(state, &media.media_path, None) {
            assets.push(asset);
        }
    }

    if assets.len() < MAX_ORGANIZE_IMAGES {
        if let Some(cover_rel) = item
            .link_metadata
            .as_ref()
            .and_then(|m| m.image_media_path.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !assets.iter().any(|a| a.relative_path == cover_rel) {
                if let Ok(asset) =
                    build_asset_from_relative(state, cover_rel, Some("link_cover".to_string()))
                {
                    assets.push(asset);
                }
            }
        }
    }

    assets
}

#[allow(clippy::too_many_arguments)]
async fn organize_single_with_context(
    state: &AppState,
    adapter: &dyn ReverseProvider,
    ctx: &ProviderCallContext,
    request_id: &str,
    item_id: &str,
    model: &str,
    instruction: Option<&str>,
    overwrite_title: bool,
    app: Option<&AppHandle>,
    completed_so_far: u32,
    total_count: u32,
) -> AppResult<OrganizeItemOutcome> {
    let item_started = Instant::now();

    let (item, categories, tags) = state.with_db(|conn| {
        let item = crate::db::get_knowledge_item(conn, state, item_id)?;
        let categories = crate::db::list_knowledge_categories(conn)?;
        let tags = crate::db::list_knowledge_tags(conn, None)?;
        Ok((item, categories, tags))
    })?;

    let category_names: Vec<String> = categories.into_iter().map(|c| c.name).collect();
    let tag_names: Vec<String> = tags.into_iter().map(|t| t.name).collect();
    let image_assets =
        collect_organize_image_assets(state, &item, adapter.capabilities().supports_image);

    if ctx.cancel.is_cancelled() {
        return Err(AppError::cancelled());
    }

    let base_pct = if total_count <= 1 {
        45
    } else {
        ((completed_so_far as f64 / total_count as f64) * 100.0).round() as u8
    };
    emit_organize_progress(
        app,
        request_id,
        Some(&item.id),
        OrganizeProgressStage::CallingProvider,
        base_pct.clamp(10, 90),
        completed_so_far,
        total_count,
        if total_count <= 1 {
            format!("正在调用 {} ({}) 整理条目...", ctx.config.name, model)
        } else {
            format!(
                "正在使用 {} ({}) 整理第 {} / {} 条灵感...",
                ctx.config.name,
                model,
                completed_so_far + 1,
                total_count
            )
        },
    );

    let input = ProviderOrganizeInput {
        request_id: request_id.to_string(),
        item: item.clone(),
        existing_categories: category_names.clone(),
        existing_tags: tag_names,
        model: model.to_string(),
        instruction: instruction.map(ToString::to_string),
        overwrite_title,
        image_assets,
    };

    let output = adapter.organize(ctx, &input).await?;

    if total_count <= 1 {
        emit_organize_progress(
            app,
            request_id,
            Some(&item.id),
            OrganizeProgressStage::Saving,
            90,
            0,
            1,
            "正在保存撤销快照并写入整理结果...",
        );
    }

    let mut effective_result = output.result;
    // Guarantee category strictly belongs to existing categories (never auto-creates new ones)
    effective_result.category_name = resolve_existing_category_name(
        Some(effective_result.category_name.as_str()),
        &category_names,
    );
    // Protect user-authored non-empty title unless caller explicitly sets `overwrite_title = true`
    let preserve_existing_title = !overwrite_title;
    if preserve_existing_title && !item.title.trim().is_empty() {
        effective_result.title = item.title.clone();
    }

    let organized_by = format!("{} / {}", ctx.config.name, output.model_used);
    let updated_item = state.with_db(|conn| {
        crate::db::apply_knowledge_organize_result_with_meta(
            conn,
            state,
            &item.id,
            &effective_result,
            preserve_existing_title,
            Some(organized_by.as_str()),
        )
    })?;

    Ok(OrganizeItemOutcome {
        request_id: request_id.to_string(),
        item: updated_item,
        organize_result: effective_result,
        provider_id: ctx.config.id.clone(),
        provider_kind: ctx.config.kind,
        model_used: output.model_used,
        elapsed_ms: item_started.elapsed().as_millis().max(1) as u64,
        notice: output.notice,
    })
}

/// Manually organizes a single knowledge item, saving a pre-organize undo snapshot
/// and emitting `origicue://organize-progress` + `origicue://knowledge-changed`.
pub async fn execute_organize_item(
    app: Option<&AppHandle>,
    state: &AppState,
    request: OrganizeKnowledgeRequest,
) -> AppResult<OrganizeItemOutcome> {
    let item_id = request.item_id.trim().to_string();
    if item_id.is_empty() {
        return Err(AppError::validation("缺少待整理的知识条目 ID。"));
    }

    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("org-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let settings = state.with_db(crate::db::get_app_settings)?;
    let (config, model, adapter) = resolve_organize_provider_and_model(
        state,
        &settings,
        request.provider_id.as_deref(),
        request.model.as_deref(),
    )?;

    emit_organize_progress(
        app,
        &request_id,
        Some(&item_id),
        OrganizeProgressStage::Preparing,
        10,
        0,
        1,
        format!("正在准备整理任务（{} / {}）...", config.name, model),
    );

    let api_key = load_provider_api_key(&config)?;
    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };

    let overwrite_title = request.overwrite_title.unwrap_or(false);
    let outcome = match organize_single_with_context(
        state,
        adapter.as_ref(),
        &ctx,
        &request_id,
        &item_id,
        &model,
        request.instruction.as_deref(),
        overwrite_title,
        app,
        0,
        1,
    )
    .await
    {
        Ok(res) => res,
        Err(err) => {
            let stage = if err.code == ErrorCode::Cancelled {
                OrganizeProgressStage::Cancelled
            } else {
                OrganizeProgressStage::Failed
            };
            emit_organize_progress(
                app,
                &request_id,
                Some(&item_id),
                stage,
                0,
                0,
                1,
                &err.message,
            );
            return Err(err);
        }
    };

    emit_knowledge_changed(
        app,
        KnowledgeChangeReason::Organized,
        vec![outcome.item.id.clone()],
    );

    emit_organize_progress(
        app,
        &request_id,
        Some(&outcome.item.id),
        OrganizeProgressStage::Completed,
        100,
        1,
        1,
        "知识条目整理完成，可随时一键撤销。",
    );

    Ok(outcome)
}

/// Manually organizes a batch of selected knowledge items (or all `inbox` items) serially.
/// Respects `CancelToken` between and during provider calls; individual item failures are recorded
/// without aborting remaining items.
pub async fn execute_batch_organize(
    app: Option<&AppHandle>,
    state: &AppState,
    request: BatchOrganizeKnowledgeRequest,
) -> AppResult<BatchOrganizeResult> {
    let started = Instant::now();
    let request_id = request
        .request_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("batch-org-{}", uuid::Uuid::new_v4().simple()));

    let cancel = state.register_cancellation(&request_id);
    let _cleanup_guard = CancellationCleanupGuard {
        state,
        request_id: request_id.clone(),
    };

    let settings = state.with_db(crate::db::get_app_settings)?;
    let (config, model, adapter) = resolve_organize_provider_and_model(
        state,
        &settings,
        request.provider_id.as_deref(),
        request.model.as_deref(),
    )?;
    let api_key = load_provider_api_key(&config)?;

    // Resolve target item IDs
    let target_ids: Vec<String> = match request.item_ids {
        Some(ids) if !ids.is_empty() => {
            let mut deduped = Vec::new();
            for raw in ids {
                let id = raw.trim().to_string();
                if !id.is_empty() && !deduped.contains(&id) {
                    deduped.push(id);
                }
            }
            deduped
        }
        _ => {
            let inbox_only = request.inbox_only.unwrap_or(true);
            let query = KnowledgeQuery {
                status: if inbox_only {
                    Some("inbox".to_string())
                } else {
                    None
                },
                limit: Some(MAX_BATCH_INBOX_ITEMS),
                ..Default::default()
            };
            let listed =
                state.with_db(|conn| crate::db::list_knowledge_items(conn, state, &query))?;
            listed.items.into_iter().map(|it| it.id).collect()
        }
    };

    let total_requested = target_ids.len() as u32;
    if total_requested == 0 {
        emit_organize_progress(
            app,
            &request_id,
            None,
            OrganizeProgressStage::Completed,
            100,
            0,
            0,
            "当前没有需要整理的知识条目。",
        );
        return Ok(BatchOrganizeResult {
            request_id,
            total_requested: 0,
            succeeded: Vec::new(),
            failed: Vec::new(),
            cancelled: false,
            elapsed_ms: started.elapsed().as_millis().max(1) as u64,
        });
    }

    emit_organize_progress(
        app,
        &request_id,
        None,
        OrganizeProgressStage::Preparing,
        5,
        0,
        total_requested,
        format!(
            "开始批量整理共 {} 条灵感（{} / {}）...",
            total_requested, config.name, model
        ),
    );

    let ctx = ProviderCallContext {
        config: config.clone(),
        api_key,
        settings,
        cancel: cancel.clone(),
    };

    let mut succeeded: Vec<OrganizeItemOutcome> = Vec::new();
    let mut failed: Vec<BatchOrganizeItemFailure> = Vec::new();
    let mut cancelled = false;

    for (idx, item_id) in target_ids.iter().enumerate() {
        let completed_count = idx as u32;
        if cancel.is_cancelled() {
            cancelled = true;
            emit_organize_progress(
                app,
                &request_id,
                Some(item_id),
                OrganizeProgressStage::Cancelled,
                ((completed_count as f64 / total_requested as f64) * 100.0).round() as u8,
                completed_count,
                total_requested,
                format!("批量整理已取消（已完成 {} / {} 条）。", succeeded.len(), total_requested),
            );
            break;
        }

        let fallback_title = state
            .with_db(|conn| crate::db::get_knowledge_item(conn, state, item_id))
            .map(|it| it.title)
            .unwrap_or_default();

        let overwrite_title = request.overwrite_title.unwrap_or(false);
        match organize_single_with_context(
            state,
            adapter.as_ref(),
            &ctx,
            &request_id,
            item_id,
            &model,
            request.instruction.as_deref(),
            overwrite_title,
            app,
            completed_count,
            total_requested,
        )
        .await
        {
            Ok(outcome) => {
                succeeded.push(outcome);
            }
            Err(err) if err.code == ErrorCode::Cancelled => {
                cancelled = true;
                emit_organize_progress(
                    app,
                    &request_id,
                    Some(item_id),
                    OrganizeProgressStage::Cancelled,
                    ((completed_count as f64 / total_requested as f64) * 100.0).round() as u8,
                    completed_count,
                    total_requested,
                    format!("批量整理已取消（已完成 {} / {} 条）。", succeeded.len(), total_requested),
                );
                break;
            }
            Err(err) => {
                failed.push(BatchOrganizeItemFailure {
                    item_id: item_id.clone(),
                    title: if fallback_title.trim().is_empty() {
                        item_id.clone()
                    } else {
                        fallback_title
                    },
                    error_message: err.message,
                });
            }
        }
    }

    if !succeeded.is_empty() {
        let updated_ids: Vec<String> = succeeded.iter().map(|o| o.item.id.clone()).collect();
        emit_knowledge_changed(app, KnowledgeChangeReason::Organized, updated_ids);
    }

    if !cancelled {
        let summary_msg = if failed.is_empty() {
            format!("批量整理已完成：成功 {} 条。", succeeded.len())
        } else {
            format!(
                "批量整理已完成：成功 {} 条，失败 {} 条。",
                succeeded.len(),
                failed.len()
            )
        };
        emit_organize_progress(
            app,
            &request_id,
            None,
            OrganizeProgressStage::Completed,
            100,
            total_requested,
            total_requested,
            &summary_msg,
        );
        send_completion_notification(app, "OrigiCue 批量整理完成", &summary_msg);
    }

    Ok(BatchOrganizeResult {
        request_id,
        total_requested,
        succeeded,
        failed,
        cancelled,
        elapsed_ms: started.elapsed().as_millis().max(1) as u64,
    })
}

/// Reverts the most recent AI organization on a knowledge item using its stored `PreOrganizeSnapshot`
/// and broadcasts `origicue://knowledge-changed` (`reason = "undone"`).
pub fn execute_undo_organize(
    app: Option<&AppHandle>,
    state: &AppState,
    item_id: &str,
) -> AppResult<KnowledgeItem> {
    let trimmed = item_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("缺少待撤销整理的知识条目 ID。"));
    }

    let restored =
        state.with_db(|conn| crate::db::undo_knowledge_organize(conn, state, trimmed))?;

    emit_knowledge_changed(
        app,
        KnowledgeChangeReason::Undone,
        vec![restored.id.clone()],
    );

    Ok(restored)
}

/// Helper for tests verifying cancel token registration without running a full Tauri window.
pub fn new_cancel_token() -> CancelToken {
    CancelToken::new()
}
