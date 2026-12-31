//! Custom Boards, Items, Multi-Maps & Canvas Tauri commands (25 commands).
//! Owned by `rust-core`.

use tauri::{AppHandle, Emitter, State};

use crate::db;
use crate::error::AppResult;
use crate::models::{
    BatchUpdateBoardMapLayoutPayload, BoardChangeReason, BoardChangedEvent, BoardDetail, BoardItem,
    BoardItemListResult, BoardMapDetail, BoardMapEdge, BoardMapNode, BoardMapSummary, BoardSummary,
    BoardTemplate, CreateBoardItemPayload, CreateBoardMapPayload, CreateBoardPayload,
    ExportBoardPayload, ExportResult, LinkBoardItemKnowledgePayload, ListBoardItemsQuery,
    ListBoardsQuery, PatchBoardItemFieldPayload, SaveBoardMapPngPayload, SaveBoardMapPngResult,
    UpdateBoardItemPayload, UpdateBoardMapPayload, UpdateBoardPayload, UpsertBoardMapEdgePayload,
    UpsertBoardMapNodePayload, EVENT_BOARD_CHANGED,
};
use crate::state::AppState;
use crate::storage;

fn emit_board_changed(
    app: &AppHandle,
    reason: BoardChangeReason,
    board_id: String,
    item_ids: Vec<String>,
    map_id: Option<String>,
) {
    let _ = app.emit(
        EVENT_BOARD_CHANGED,
        BoardChangedEvent {
            reason,
            board_id,
            item_ids,
            map_id,
        },
    );
}

// --- Boards & Templates ---

#[tauri::command]
pub fn list_board_templates() -> AppResult<Vec<BoardTemplate>> {
    Ok(db::builtin_board_templates())
}

#[tauri::command]
pub fn list_boards(
    state: State<'_, AppState>,
    query: Option<ListBoardsQuery>,
) -> AppResult<Vec<BoardSummary>> {
    state.with_db(|conn| db::list_boards(conn, query.as_ref()))
}

#[tauri::command]
pub fn get_board(state: State<'_, AppState>, id: String) -> AppResult<BoardDetail> {
    state.with_db(|conn| db::get_board(conn, &state, &id))
}

#[tauri::command]
pub fn create_board(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: CreateBoardPayload,
) -> AppResult<BoardDetail> {
    let detail = state.with_db(|conn| db::create_board(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::BoardCreated,
        detail.summary.id.clone(),
        Vec::new(),
        None,
    );
    Ok(detail)
}

#[tauri::command]
pub fn update_board(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    payload: UpdateBoardPayload,
) -> AppResult<BoardDetail> {
    let detail = state.with_db(|conn| db::update_board(conn, &state, &id, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::BoardUpdated,
        detail.summary.id.clone(),
        Vec::new(),
        None,
    );
    Ok(detail)
}

#[tauri::command]
pub fn delete_board(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.with_db(|conn| db::delete_board(conn, &id))?;
    emit_board_changed(&app, BoardChangeReason::BoardDeleted, id, Vec::new(), None);
    Ok(())
}

#[tauri::command]
pub fn export_board(
    state: State<'_, AppState>,
    payload: ExportBoardPayload,
) -> AppResult<ExportResult> {
    let (board, items, maps) =
        state.with_db(|conn| db::load_board_export_bundle(conn, &state, &payload.board_id))?;
    storage::export_board_package(
        &state,
        &board,
        &items,
        &maps,
        payload.format,
        payload.output_path.as_deref(),
    )
}

// --- Board Items ---

#[tauri::command]
pub fn list_board_items(
    state: State<'_, AppState>,
    query: ListBoardItemsQuery,
) -> AppResult<BoardItemListResult> {
    state.with_db(|conn| db::list_board_items(conn, &state, &query))
}

#[tauri::command]
pub fn get_board_item(state: State<'_, AppState>, id: String) -> AppResult<BoardItem> {
    state.with_db(|conn| db::get_board_item(conn, &state, &id))
}

#[tauri::command]
pub fn create_board_item(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: CreateBoardItemPayload,
) -> AppResult<BoardItem> {
    let item = state.with_db(|conn| db::create_board_item(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::ItemCreated,
        item.board_id.clone(),
        vec![item.id.clone()],
        None,
    );
    Ok(item)
}

#[tauri::command]
pub fn update_board_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    payload: UpdateBoardItemPayload,
) -> AppResult<BoardItem> {
    let item = state.with_db(|conn| db::update_board_item(conn, &state, &id, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::ItemUpdated,
        item.board_id.clone(),
        vec![item.id.clone()],
        None,
    );
    Ok(item)
}

#[tauri::command]
pub fn delete_board_item(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    let board_id = state.with_db(|conn| db::delete_board_item(conn, &id))?;
    emit_board_changed(&app, BoardChangeReason::ItemDeleted, board_id, vec![id], None);
    Ok(())
}

#[tauri::command]
pub fn patch_board_item_field(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: PatchBoardItemFieldPayload,
) -> AppResult<BoardItem> {
    let item = state.with_db(|conn| db::patch_board_item_field(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::ItemFieldPatched,
        item.board_id.clone(),
        vec![item.id.clone()],
        None,
    );
    Ok(item)
}

#[tauri::command]
pub fn link_board_item_knowledge(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: LinkBoardItemKnowledgePayload,
) -> AppResult<BoardItem> {
    let item = state.with_db(|conn| db::link_board_item_knowledge(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::ItemUpdated,
        item.board_id.clone(),
        vec![item.id.clone()],
        None,
    );
    Ok(item)
}

// --- Multi-Maps & Canvas ---

#[tauri::command]
pub fn list_board_maps(
    state: State<'_, AppState>,
    board_id: String,
) -> AppResult<Vec<BoardMapSummary>> {
    state.with_db(|conn| db::list_board_maps(conn, &board_id))
}

#[tauri::command]
pub fn get_board_map(state: State<'_, AppState>, map_id: String) -> AppResult<BoardMapDetail> {
    state.with_db(|conn| db::get_board_map(conn, &state, &map_id))
}

#[tauri::command]
pub fn create_board_map(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: CreateBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    let detail = state.with_db(|conn| db::create_board_map(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapCreated,
        detail.map.board_id.clone(),
        Vec::new(),
        Some(detail.map.id.clone()),
    );
    Ok(detail)
}

#[tauri::command]
pub fn update_board_map(
    app: AppHandle,
    state: State<'_, AppState>,
    map_id: String,
    payload: UpdateBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    let detail = state.with_db(|conn| db::update_board_map(conn, &state, &map_id, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapUpdated,
        detail.map.board_id.clone(),
        Vec::new(),
        Some(detail.map.id.clone()),
    );
    Ok(detail)
}

#[tauri::command]
pub fn delete_board_map(
    app: AppHandle,
    state: State<'_, AppState>,
    map_id: String,
) -> AppResult<()> {
    let board_id = state.with_db(|conn| db::delete_board_map(conn, &map_id))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapDeleted,
        board_id,
        Vec::new(),
        Some(map_id),
    );
    Ok(())
}

#[tauri::command]
pub fn upsert_board_map_node(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: UpsertBoardMapNodePayload,
) -> AppResult<BoardMapNode> {
    let (node, board_id) = state.with_db(|conn| db::upsert_board_map_node(conn, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapLayoutUpdated,
        board_id,
        node.item_id.clone().into_iter().collect(),
        Some(node.map_id.clone()),
    );
    Ok(node)
}

#[tauri::command]
pub fn delete_board_map_node(
    app: AppHandle,
    state: State<'_, AppState>,
    node_id: String,
) -> AppResult<()> {
    let (board_id, map_id) = state.with_db(|conn| db::delete_board_map_node(conn, &node_id))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapLayoutUpdated,
        board_id,
        Vec::new(),
        Some(map_id),
    );
    Ok(())
}

#[tauri::command]
pub fn batch_update_board_map_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: BatchUpdateBoardMapLayoutPayload,
) -> AppResult<BoardMapDetail> {
    let detail = state.with_db(|conn| db::batch_update_board_map_layout(conn, &state, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapLayoutUpdated,
        detail.map.board_id.clone(),
        Vec::new(),
        Some(detail.map.id.clone()),
    );
    Ok(detail)
}

#[tauri::command]
pub fn upsert_board_map_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: UpsertBoardMapEdgePayload,
) -> AppResult<BoardMapEdge> {
    let (edge, board_id) = state.with_db(|conn| db::upsert_board_map_edge(conn, &payload))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapLayoutUpdated,
        board_id,
        Vec::new(),
        Some(edge.map_id.clone()),
    );
    Ok(edge)
}

#[tauri::command]
pub fn delete_board_map_edge(
    app: AppHandle,
    state: State<'_, AppState>,
    edge_id: String,
) -> AppResult<()> {
    let (board_id, map_id) = state.with_db(|conn| db::delete_board_map_edge(conn, &edge_id))?;
    emit_board_changed(
        &app,
        BoardChangeReason::MapLayoutUpdated,
        board_id,
        Vec::new(),
        Some(map_id),
    );
    Ok(())
}

#[tauri::command]
pub fn save_board_map_png(
    state: State<'_, AppState>,
    payload: SaveBoardMapPngPayload,
) -> AppResult<SaveBoardMapPngResult> {
    // Verify the referenced map exists before writing PNG
    let _ = state.with_db(|conn| db::get_board_map(conn, &state, &payload.map_id))?;
    storage::save_board_map_png_file(&payload.png_base64, &payload.output_path)
}
