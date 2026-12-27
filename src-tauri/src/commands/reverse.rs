//! Reverse prompt analysis, iterative refinement, provider connection test, model discovery,
//! cancellation, and clipboard bridge commands.
//! Owned by `rust-providers`.

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::{
    ClipboardBridgePackage, ClipboardBridgeParsePayload, ClipboardBridgePreparePayload,
    ProviderModelListResult, ProviderTestResult, RefineReverseRequest, ReverseRequest,
    ReverseResult,
};
use crate::state::AppState;

#[tauri::command]
pub async fn test_provider_connection(
    state: State<'_, AppState>,
    provider_id: String,
    model_override: Option<String>,
) -> AppResult<ProviderTestResult> {
    crate::providers::test_provider(&state, &provider_id, model_override.as_deref()).await
}

#[tauri::command]
pub async fn list_provider_models(
    state: State<'_, AppState>,
    provider_id: String,
) -> AppResult<ProviderModelListResult> {
    crate::providers::list_provider_models(&state, &provider_id).await
}

#[tauri::command]
pub async fn run_reverse_analysis(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ReverseRequest,
) -> AppResult<ReverseResult> {
    crate::providers::execute_reverse(Some(&app), &state, payload).await
}

#[tauri::command]
pub async fn refine_reverse_analysis(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: RefineReverseRequest,
) -> AppResult<ReverseResult> {
    crate::providers::execute_refine(Some(&app), &state, payload).await
}

#[tauri::command]
pub fn cancel_reverse_analysis(
    state: State<'_, AppState>,
    request_id: String,
) -> AppResult<bool> {
    Ok(state.cancel_request(&request_id))
}

#[tauri::command]
pub fn prepare_clipboard_bridge_package(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardBridgePreparePayload,
) -> AppResult<ClipboardBridgePackage> {
    crate::providers::clipboard_bridge::prepare_clipboard_package(Some(&app), &state, &payload)
}

#[tauri::command]
pub fn parse_clipboard_bridge_response(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardBridgeParsePayload,
) -> AppResult<ReverseResult> {
    crate::providers::clipboard_bridge::parse_clipboard_response(Some(&app), &state, &payload)
}
