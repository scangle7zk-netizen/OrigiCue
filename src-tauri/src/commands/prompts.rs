//! Prompt & PromptVersion CRUD, rollback, and one-click reverse archiving Tauri commands.
//! Owned by `rust-core`.

use tauri::State;

use crate::db;
use crate::error::AppResult;
use crate::models::{
    CreatePromptPayload, CreatePromptVersionPayload, ListPromptsQuery, PromptDetail, PromptSummary,
    RollbackPromptVersionPayload, SaveReverseToProjectPayload, UpdatePromptPayload,
};
use crate::state::AppState;

#[tauri::command]
pub fn list_prompts(
    state: State<'_, AppState>,
    query: ListPromptsQuery,
) -> AppResult<Vec<PromptSummary>> {
    state.with_db(|conn| db::list_prompts(conn, &state, &query))
}

#[tauri::command]
pub fn get_prompt(state: State<'_, AppState>, id: String) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::get_prompt(conn, &state, &id))
}

#[tauri::command]
pub fn create_prompt(
    state: State<'_, AppState>,
    payload: CreatePromptPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::create_prompt(conn, &state, &payload))
}

#[tauri::command]
pub fn update_prompt(
    state: State<'_, AppState>,
    id: String,
    payload: UpdatePromptPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::update_prompt(conn, &state, &id, &payload))
}

#[tauri::command]
pub fn delete_prompt(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.with_db(|conn| db::delete_prompt(conn, &id))
}

#[tauri::command]
pub fn create_prompt_version(
    state: State<'_, AppState>,
    prompt_id: String,
    payload: CreatePromptVersionPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::create_prompt_version(conn, &state, &prompt_id, &payload))
}

#[tauri::command]
pub fn rollback_prompt_version(
    state: State<'_, AppState>,
    prompt_id: String,
    payload: RollbackPromptVersionPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::rollback_prompt_version(conn, &state, &prompt_id, &payload))
}

#[tauri::command]
pub fn save_reverse_to_project(
    state: State<'_, AppState>,
    payload: SaveReverseToProjectPayload,
) -> AppResult<PromptDetail> {
    state.with_db(|conn| db::save_reverse_to_project(conn, &state, &payload))
}
