//! Manually-triggered AI Board Schema & Series Map Generation + Clipboard Bridge Tauri commands (6 commands).
//! Owned by `rust-providers`.

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::{
    AiGenerateBoardMapOutcome, AiGenerateBoardMapRequest, AiGenerateBoardSchemaOutcome,
    AiGenerateBoardSchemaRequest, ApplyGeneratedBoardMapPayload, BoardMapDetail,
    ClipboardBoardAiPackage, ClipboardBoardAiParsePayload, ClipboardBoardAiParseResult,
    ClipboardBoardAiPreparePayload,
};
use crate::state::AppState;

#[tauri::command]
pub async fn ai_generate_board_schema(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: AiGenerateBoardSchemaRequest,
) -> AppResult<AiGenerateBoardSchemaOutcome> {
    crate::providers::execute_generate_board_schema(Some(&app), &state, payload).await
}

#[tauri::command]
pub async fn ai_generate_board_map(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: AiGenerateBoardMapRequest,
) -> AppResult<AiGenerateBoardMapOutcome> {
    crate::providers::execute_generate_board_map(Some(&app), &state, payload).await
}

#[tauri::command]
pub fn cancel_board_ai_generation(
    state: State<'_, AppState>,
    request_id: String,
) -> AppResult<bool> {
    Ok(state.cancel_request(&request_id))
}

#[tauri::command]
pub fn prepare_clipboard_board_ai_package(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardBoardAiPreparePayload,
) -> AppResult<ClipboardBoardAiPackage> {
    crate::providers::clipboard_bridge::prepare_clipboard_board_ai(Some(&app), &state, &payload)
}

#[tauri::command]
pub fn parse_clipboard_board_ai_response(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ClipboardBoardAiParsePayload,
) -> AppResult<ClipboardBoardAiParseResult> {
    crate::providers::clipboard_bridge::parse_clipboard_board_ai(Some(&app), &state, &payload)
}

#[tauri::command]
pub fn apply_generated_board_map(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ApplyGeneratedBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    crate::providers::execute_apply_generated_board_map(Some(&app), &state, payload)
}
