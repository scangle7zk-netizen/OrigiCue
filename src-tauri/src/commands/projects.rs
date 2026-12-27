//! Project CRUD & Markdown/JSON export Tauri commands.
//! Owned by `rust-core`.

use tauri::State;

use crate::db;
use crate::error::AppResult;
use crate::models::{
    CreateProjectPayload, ExportProjectPayload, ExportResult, ListProjectsQuery, ProjectDetail,
    ProjectSummary, UpdateProjectPayload,
};
use crate::state::AppState;
use crate::storage;

#[tauri::command]
pub fn list_projects(
    state: State<'_, AppState>,
    query: Option<ListProjectsQuery>,
) -> AppResult<Vec<ProjectSummary>> {
    state.with_db(|conn| db::list_projects(conn, &state, query.as_ref()))
}

#[tauri::command]
pub fn get_project(state: State<'_, AppState>, id_or_slug: String) -> AppResult<ProjectDetail> {
    state.with_db(|conn| db::get_project(conn, &state, &id_or_slug))
}

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    payload: CreateProjectPayload,
) -> AppResult<ProjectDetail> {
    state.with_db(|conn| db::create_project(conn, &state, &payload))
}

#[tauri::command]
pub fn update_project(
    state: State<'_, AppState>,
    id: String,
    payload: UpdateProjectPayload,
) -> AppResult<ProjectDetail> {
    state.with_db(|conn| db::update_project(conn, &state, &id, &payload))
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.with_db(|conn| db::delete_project(conn, &id))
}

#[tauri::command]
pub fn export_project(
    state: State<'_, AppState>,
    payload: ExportProjectPayload,
) -> AppResult<ExportResult> {
    let (project, bundles) =
        state.with_db(|conn| db::load_project_export_bundles(conn, &state, &payload.project_id))?;

    storage::export_project_package(
        &state,
        &project,
        &bundles,
        payload.format,
        payload.output_path.as_deref(),
    )
}
