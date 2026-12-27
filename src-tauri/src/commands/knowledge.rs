//! Personal Knowledge Base / Inspiration Box Tauri commands (CRUD, FTS5 search, categories,
//! tags, reverse/project bridging, and export).
//! Owned by `rust-core`.

use tauri::{AppHandle, Emitter, State};

use crate::db;
use crate::error::AppResult;
use crate::models::{
    BatchUpdateKnowledgePayload, CreateKnowledgeItemPayload, DropzoneCapturedEvent,
    ExportKnowledgePayload, ExportResult, KnowledgeCaptureSource, KnowledgeCategory,
    KnowledgeChangeReason, KnowledgeChangedEvent, KnowledgeItem, KnowledgeListResult,
    KnowledgeQuery, KnowledgeTag, PromptDetail, SaveKnowledgeToProjectPayload,
    SaveReverseToKnowledgePayload, UpdateKnowledgeItemPayload, UpsertKnowledgeCategoryPayload,
    EVENT_DROPZONE_CAPTURED, EVENT_KNOWLEDGE_CHANGED,
};
use crate::state::AppState;
use crate::storage;

fn emit_knowledge_changed(app: &AppHandle, reason: KnowledgeChangeReason, item_ids: Vec<String>) {
    let _ = app.emit(
        EVENT_KNOWLEDGE_CHANGED,
        KnowledgeChangedEvent { reason, item_ids },
    );
}

#[tauri::command]
pub fn list_knowledge_items(
    state: State<'_, AppState>,
    query: Option<KnowledgeQuery>,
) -> AppResult<KnowledgeListResult> {
    let effective = query.unwrap_or_default();
    state.with_db(|conn| db::list_knowledge_items(conn, &state, &effective))
}

#[tauri::command]
pub fn get_knowledge_item(state: State<'_, AppState>, id: String) -> AppResult<KnowledgeItem> {
    state.with_db(|conn| db::get_knowledge_item(conn, &state, &id))
}

#[tauri::command]
pub fn create_knowledge_item(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: CreateKnowledgeItemPayload,
) -> AppResult<KnowledgeItem> {
    let item = state.with_db(|conn| db::create_knowledge_item(conn, &state, &payload))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::Created, vec![item.id.clone()]);

    if item.captured_via == KnowledgeCaptureSource::Dropzone {
        let display_title = if item.title.trim().is_empty() {
            "新收集的灵感".to_string()
        } else {
            item.title.clone()
        };
        let _ = app.emit(
            EVENT_DROPZONE_CAPTURED,
            DropzoneCapturedEvent {
                item_id: item.id.clone(),
                kind: item.kind,
                title: display_title,
            },
        );
    }

    Ok(item)
}

#[tauri::command]
pub fn update_knowledge_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    payload: UpdateKnowledgeItemPayload,
) -> AppResult<KnowledgeItem> {
    let updated = state.with_db(|conn| db::update_knowledge_item(conn, &state, &id, &payload))?;
    emit_knowledge_changed(
        &app,
        KnowledgeChangeReason::Updated,
        vec![updated.id.clone()],
    );
    Ok(updated)
}

#[tauri::command]
pub fn delete_knowledge_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    state.with_db(|conn| db::delete_knowledge_item(conn, &id))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::Deleted, vec![id]);
    Ok(())
}

#[tauri::command]
pub fn batch_update_knowledge_items(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: BatchUpdateKnowledgePayload,
) -> AppResult<u32> {
    let count = state.with_db(|conn| db::batch_update_knowledge_items(conn, &payload))?;
    let reason = if payload.delete == Some(true) {
        KnowledgeChangeReason::Deleted
    } else {
        KnowledgeChangeReason::BatchUpdated
    };
    emit_knowledge_changed(&app, reason, payload.item_ids);
    Ok(count)
}

#[tauri::command]
pub fn list_knowledge_categories(state: State<'_, AppState>) -> AppResult<Vec<KnowledgeCategory>> {
    state.with_db(db::list_knowledge_categories)
}

#[tauri::command]
pub fn upsert_knowledge_category(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: UpsertKnowledgeCategoryPayload,
) -> AppResult<KnowledgeCategory> {
    let category = state.with_db(|conn| db::upsert_knowledge_category(conn, &payload))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::CategoriesChanged, Vec::new());
    Ok(category)
}

#[tauri::command]
pub fn reorder_knowledge_categories(
    app: AppHandle,
    state: State<'_, AppState>,
    category_ids: Vec<String>,
) -> AppResult<Vec<KnowledgeCategory>> {
    let categories =
        state.with_db(|conn| db::reorder_knowledge_categories(conn, &category_ids))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::CategoriesChanged, Vec::new());
    Ok(categories)
}

#[tauri::command]
pub fn delete_knowledge_category(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    state.with_db(|conn| db::delete_knowledge_category(conn, &id))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::CategoriesChanged, Vec::new());
    Ok(())
}

#[tauri::command]
pub fn list_knowledge_tags(
    state: State<'_, AppState>,
    q: Option<String>,
) -> AppResult<Vec<KnowledgeTag>> {
    state.with_db(|conn| db::list_knowledge_tags(conn, q.as_deref()))
}

#[tauri::command]
pub fn rename_knowledge_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    new_name: String,
) -> AppResult<KnowledgeTag> {
    let (tag, affected) = state.with_db(|conn| db::rename_knowledge_tag(conn, &id, &new_name))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::TagsChanged, affected);
    Ok(tag)
}

#[tauri::command]
pub fn merge_knowledge_tags(
    app: AppHandle,
    state: State<'_, AppState>,
    source_tag_id: String,
    target_tag_id: String,
) -> AppResult<KnowledgeTag> {
    let (tag, affected) =
        state.with_db(|conn| db::merge_knowledge_tags(conn, &source_tag_id, &target_tag_id))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::TagsChanged, affected);
    Ok(tag)
}

#[tauri::command]
pub fn delete_knowledge_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    let affected = state.with_db(|conn| db::delete_knowledge_tag(conn, &id))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::TagsChanged, affected);
    Ok(())
}

#[tauri::command]
pub fn save_reverse_to_knowledge(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: SaveReverseToKnowledgePayload,
) -> AppResult<KnowledgeItem> {
    let item = state.with_db(|conn| db::save_reverse_to_knowledge(conn, &state, &payload))?;
    emit_knowledge_changed(&app, KnowledgeChangeReason::Created, vec![item.id.clone()]);
    Ok(item)
}

#[tauri::command]
pub fn save_knowledge_to_project(
    state: State<'_, AppState>,
    payload: SaveKnowledgeToProjectPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::save_knowledge_to_project(conn, &state, &payload))
}

#[tauri::command]
pub fn export_knowledge(
    state: State<'_, AppState>,
    payload: ExportKnowledgePayload,
) -> AppResult<ExportResult> {
    let mut query = payload.query.unwrap_or_default();
    if payload.category_id.is_some() {
        query.category_id = payload.category_id;
    }
    // Export all matching items without pagination truncation
    query.limit = Some(10_000);
    query.offset = Some(0);

    let (list_res, categories) = state.with_db(|conn| {
        let list = db::list_knowledge_items(conn, &state, &query)?;
        let cats = db::list_knowledge_categories(conn)?;
        Ok((list, cats))
    })?;

    storage::export_knowledge_package(
        &state,
        &list_res.items,
        &categories,
        payload.format,
        payload.output_path.as_deref(),
    )
}
