//! Link metadata fetching and manually-triggered AI knowledge organization Tauri commands.
//! Owned by `rust-providers`.

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::{
    BatchOrganizeKnowledgeRequest, BatchOrganizeResult, ClipboardOrganizePackage,
    ClipboardOrganizeParsePayload, ClipboardOrganizePreparePayload, FetchLinkMetadataPayload,
    KnowledgeItem, LinkMetadata, OrganizeItemOutcome, OrganizeKnowledgeRequest,
};
use crate::state::AppState;

#[tauri::command]
pub async fn fetch_link_metadata(
    state: State<'_, AppState>,
    payload: FetchLinkMetadataPayload,
) -> AppResult<LinkMetadata> {
    crate::linkmeta::fetch_link_metadata_internal(&state, &payload).await
}

#[tauri::command]
pub async fn organize_knowledge_item(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: OrganizeKnowledgeRequest,
) -> AppResult<OrganizeItemOutcome> {
    crate::providers::execute_organize_item(Some(&app), &state, payload).await
}

#[tauri::command]
pub async fn batch_organize_knowledge(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: BatchOrganizeKnowledgeRequest,
) -> AppResult<BatchOrganizeResult> {
    crate::providers::execute_batch_organize(Some(&app), &state, payload).await
}

#[tauri::command]
pub fn cancel_knowledge_organize(
    state: State<'_, AppState>,
    request_id: String,
) -> AppResult<bool> {
    Ok(state.cancel_request(&request_id))
}

#[tauri::command]
pub fn undo_knowledge_organize(
    app: AppHandle,
    state: State<'_, AppState>,
    item_id: String,
) -> AppResult<KnowledgeItem> {
    crate::providers::execute_undo_organize(Some(&app), &state, &item_id)
}

#[tauri::command]
pub fn prepare_clipboard_organize_package(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardOrganizePreparePayload,
) -> AppResult<ClipboardOrganizePackage> {
    crate::providers::clipboard_bridge::prepare_clipboard_organize(Some(&app), &state, &payload)
}

#[tauri::command]
pub fn parse_clipboard_organize_response(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardOrganizeParsePayload,
) -> AppResult<OrganizeItemOutcome> {
    crate::providers::clipboard_bridge::parse_clipboard_organize(Some(&app), &state, &payload)
}
