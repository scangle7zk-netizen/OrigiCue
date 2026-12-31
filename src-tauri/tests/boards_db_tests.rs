//! Integration tests for Custom Boards & Series Maps (SQLite v7 schema, 5 templates,
//! 8 custom field types, atomic counter patching, FK cascades + knowledge unlink,
//! multi-map shared item sync, transactional batch layout, Markdown+Mermaid/JSON export,
//! and secure PNG saving).

use std::collections::HashMap;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};

use origicue_desktop_lib::db;
use origicue_desktop_lib::error::ErrorCode;
use origicue_desktop_lib::models::{
    BatchUpdateBoardMapLayoutPayload, BoardFieldDef, BoardFieldType, BoardMapDirection,
    BoardMapEdgeType, BoardMapNodeLayoutPatch, BoardMapNodeType, BoardMapViewport,
    BoardSelectOption, BoardTemplateId, BoardViewMode, CreateBoardItemPayload,
    CreateBoardMapPayload, CreateBoardPayload, CreateKnowledgeItemPayload, ExportFormat,
    LinkBoardItemKnowledgePayload, ListBoardItemsQuery, PatchBoardItemFieldPayload,
    UpsertBoardMapEdgePayload, UpsertBoardMapNodePayload,
};
use origicue_desktop_lib::state::AppState;
use origicue_desktop_lib::storage;

fn setup_state() -> (tempfile::TempDir, AppState) {
    let dir = tempfile::tempdir().expect("tempdir");
    let state = AppState::new(dir.path().to_path_buf()).expect("AppState::new");
    state
        .with_db(db::init_database)
        .expect("init_database should succeed");
    (dir, state)
}

fn make_png_bytes() -> Vec<u8> {
    let img = RgbaImage::from_pixel(24, 16, Rgba([99, 102, 241, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

fn opt(value: &str, label: &str, color: &str) -> BoardSelectOption {
    BoardSelectOption {
        value: value.to_string(),
        label: label.to_string(),
        color: color.to_string(),
    }
}

fn all_eight_field_defs() -> Vec<BoardFieldDef> {
    vec![
        BoardFieldDef {
            id: "status".to_string(),
            name: "观影状态".to_string(),
            field_type: BoardFieldType::Select,
            options: vec![
                opt("unwatched", "未看", "#64748b"),
                opt("watching", "在看", "#3b82f6"),
                opt("watched", "已看", "#10b981"),
            ],
            is_primary_status: true,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: None,
            show_on_card: true,
            sort_order: 10,
        },
        BoardFieldDef {
            id: "watch_count".to_string(),
            name: "观看次数".to_string(),
            field_type: BoardFieldType::Counter,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: true,
            counter_unit: Some("遍".to_string()),
            counter_max: Some(3),
            rating_max: None,
            placeholder: None,
            show_on_card: true,
            sort_order: 20,
        },
        BoardFieldDef {
            id: "rating".to_string(),
            name: "评分".to_string(),
            field_type: BoardFieldType::Rating,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: Some(5),
            placeholder: None,
            show_on_card: true,
            sort_order: 30,
        },
        BoardFieldDef {
            id: "genres".to_string(),
            name: "类型".to_string(),
            field_type: BoardFieldType::Multiselect,
            options: vec![opt("科幻", "科幻", "#3b82f6"), opt("奇幻", "奇幻", "#8b5cf6")],
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: None,
            show_on_card: true,
            sort_order: 40,
        },
        BoardFieldDef {
            id: "watched_date".to_string(),
            name: "观影日期".to_string(),
            field_type: BoardFieldType::Date,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: None,
            show_on_card: true,
            sort_order: 50,
        },
        BoardFieldDef {
            id: "director".to_string(),
            name: "导演".to_string(),
            field_type: BoardFieldType::Text,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: Some("例如：丹尼斯·维伦纽瓦".to_string()),
            show_on_card: true,
            sort_order: 60,
        },
        BoardFieldDef {
            id: "review".to_string(),
            name: "影评".to_string(),
            field_type: BoardFieldType::Textarea,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: None,
            show_on_card: false,
            sort_order: 70,
        },
        BoardFieldDef {
            id: "ref_url".to_string(),
            name: "资料链接".to_string(),
            field_type: BoardFieldType::Url,
            options: Vec::new(),
            is_primary_status: false,
            is_primary_counter: false,
            counter_unit: None,
            counter_max: None,
            rating_max: None,
            placeholder: Some("https://...".to_string()),
            show_on_card: false,
            sort_order: 80,
        },
    ]
}

#[test]
fn builtin_templates_and_seed_once_no_resurrection() {
    let (_dir, state) = setup_state();

    // 1. All 5 built-in templates exist
    let templates = db::builtin_board_templates();
    assert_eq!(templates.len(), 5);
    let ids: Vec<BoardTemplateId> = templates.iter().map(|t| t.id).collect();
    assert!(ids.contains(&BoardTemplateId::Movies));
    assert!(ids.contains(&BoardTemplateId::Anime));
    assert!(ids.contains(&BoardTemplateId::Books));
    assert!(ids.contains(&BoardTemplateId::Games));
    assert!(ids.contains(&BoardTemplateId::Blank));

    // 2. Demo board seeded once on v7 migration with 6 items & 1 map (groups + items + note + edges)
    let boards = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list_boards");
    assert_eq!(boards.len(), 1);
    let demo = &boards[0];
    assert_eq!(demo.name, "观影记录示例");
    assert_eq!(demo.item_count, 6);
    assert_eq!(demo.map_count, 1);

    let detail = state
        .with_db(|conn| db::get_board(conn, &state, &demo.id))
        .expect("get_board demo");
    assert_eq!(detail.maps.len(), 1);
    let map_detail = state
        .with_db(|conn| db::get_board_map(conn, &state, &detail.maps[0].id))
        .expect("get_board_map demo");
    assert!(map_detail
        .nodes
        .iter()
        .any(|n| n.node_type == BoardMapNodeType::Group));
    assert!(map_detail
        .nodes
        .iter()
        .any(|n| n.node_type == BoardMapNodeType::Item));
    assert!(map_detail
        .nodes
        .iter()
        .any(|n| n.node_type == BoardMapNodeType::Note));
    assert!(!map_detail.edges.is_empty());

    // 3. Deleting the demo board + re-running init_database must NOT resurrect it
    state
        .with_db(|conn| db::delete_board(conn, &demo.id))
        .expect("delete demo board");
    state
        .with_db(db::init_database)
        .expect("idempotent re-init");
    let after = state
        .with_db(|conn| db::list_boards(conn, None))
        .expect("list_boards after delete");
    assert!(after.is_empty());
}

#[test]
fn custom_fields_validation_url_security_and_atomic_counter_clamping() {
    let (_dir, state) = setup_state();

    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "科幻影单测试板".to_string(),
                    description: Some("8 种自定义字段校验".to_string()),
                    icon: Some("film".to_string()),
                    color: Some("#6366f1".to_string()),
                    template_id: None,
                    default_view: Some(BoardViewMode::Cards),
                    fields: Some(all_eight_field_defs()),
                },
            )
        })
        .expect("create custom board");
    assert_eq!(board.summary.fields.len(), 8);

    // Reject javascript: and file: URLs on create
    for bad_url in ["javascript:alert(1)", "file:///C:/Windows/win.ini"] {
        let mut bad_vals = HashMap::new();
        bad_vals.insert("ref_url".to_string(), json!(bad_url));
        let err = state
            .with_db(|conn| {
                db::create_board_item(
                    conn,
                    &state,
                    &CreateBoardItemPayload {
                        board_id: board.summary.id.clone(),
                        title: "恶意链接测试".to_string(),
                        subtitle: None,
                        summary: None,
                        cover_media_path: None,
                        field_values: Some(bad_vals),
                        tags: None,
                        linked_knowledge_ids: None,
                        pinned: None,
                        favorite: None,
                        sort_order: None,
                    },
                )
            })
            .expect_err("unsafe url must be rejected");
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    // Create item with all 8 valid field values
    let mut vals = HashMap::new();
    vals.insert("status".to_string(), json!("unwatched"));
    vals.insert("watch_count".to_string(), json!(1));
    vals.insert("rating".to_string(), json!(4));
    vals.insert("genres".to_string(), json!(["科幻"]));
    vals.insert("watched_date".to_string(), json!("2026-12-28"));
    vals.insert("director".to_string(), json!("丹尼斯·维伦纽瓦"));
    vals.insert("review".to_string(), json!("巨物美学与低频配乐极佳"));
    vals.insert(
        "ref_url".to_string(),
        json!("https://movie.example.com/dune"),
    );

    let item = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "沙丘".to_string(),
                    subtitle: Some("Dune (2021)".to_string()),
                    summary: Some("科幻史诗".to_string()),
                    cover_media_path: None,
                    field_values: Some(vals),
                    tags: Some(vec!["IMAX".to_string()]),
                    linked_knowledge_ids: None,
                    pinned: Some(true),
                    favorite: Some(true),
                    sort_order: Some(1),
                },
            )
        })
        .expect("create valid board item");
    assert_eq!(item.field_values.get("watch_count"), Some(&json!(1)));

    // Atomic counter +1/+1/+5 clamps at counterMax = 3
    let after_inc1 = state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: item.id.clone(),
                    field_id: "watch_count".to_string(),
                    value: None,
                    counter_delta: Some(1),
                },
            )
        })
        .expect("counter +1");
    assert_eq!(after_inc1.field_values.get("watch_count"), Some(&json!(2)));

    let after_cap = state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: item.id.clone(),
                    field_id: "watch_count".to_string(),
                    value: None,
                    counter_delta: Some(5),
                },
            )
        })
        .expect("counter clamp max");
    assert_eq!(after_cap.field_values.get("watch_count"), Some(&json!(3)));

    // Atomic counter -10 clamps at >= 0
    let after_floor = state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: item.id.clone(),
                    field_id: "watch_count".to_string(),
                    value: None,
                    counter_delta: Some(-10),
                },
            )
        })
        .expect("counter clamp zero");
    assert_eq!(after_floor.field_values.get("watch_count"), Some(&json!(0)));

    // Patching URL with unsafe scheme fails; patching with http:// succeeds
    let url_err = state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: item.id.clone(),
                    field_id: "ref_url".to_string(),
                    value: Some(json!("javascript:void(0)")),
                    counter_delta: None,
                },
            )
        })
        .expect_err("patch unsafe url must fail");
    assert_eq!(url_err.code, ErrorCode::ValidationError);

    let after_url = state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: item.id.clone(),
                    field_id: "ref_url".to_string(),
                    value: Some(json!("http://127.0.0.1:8080/dune")),
                    counter_delta: None,
                },
            )
        })
        .expect("patch http url");
    assert_eq!(
        after_url.field_values.get("ref_url"),
        Some(&json!("http://127.0.0.1:8080/dune"))
    );
}

#[test]
fn foreign_key_cascades_and_knowledge_deletion_unlink_preserve_board_items() {
    let (_dir, state) = setup_state();

    // Create a board, 2 items, 1 map, 1 group, 2 item nodes, 1 note node, 1 edge, and 1 knowledge item
    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "级联测试面板".to_string(),
                    description: None,
                    icon: None,
                    color: None,
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create board");

    let ki = state
        .with_db(|conn| {
            db::create_knowledge_item(
                conn,
                &state,
                &CreateKnowledgeItemPayload {
                    title: Some("观影灵感笔记".to_string()),
                    content: Some("用于验证删除知识条目不删除面板条目".to_string()),
                    ..Default::default()
                },
            )
        })
        .expect("create knowledge item");

    let item1 = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "影片 A".to_string(),
                    subtitle: None,
                    summary: None,
                    cover_media_path: None,
                    field_values: None,
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create item1");

    let linked = state
        .with_db(|conn| {
            db::link_board_item_knowledge(
                conn,
                &state,
                &LinkBoardItemKnowledgePayload {
                    item_id: item1.id.clone(),
                    knowledge_item_id: ki.id.clone(),
                    link: true,
                },
            )
        })
        .expect("link knowledge item");
    assert_eq!(linked.linked_knowledge_ids, vec![ki.id.clone()]);

    // 1. Delete knowledge item -> board item MUST remain intact, and linked_knowledge_ids cleared
    state
        .with_db(|conn| db::delete_knowledge_item(conn, &ki.id))
        .expect("delete knowledge item");
    let item1_after_ki_del = state
        .with_db(|conn| db::get_board_item(conn, &state, &item1.id))
        .expect("board item must survive knowledge item deletion");
    assert!(
        item1_after_ki_del.linked_knowledge_ids.is_empty(),
        "deleting a knowledge item must unlink it from board items without deleting the board item"
    );

    let item2 = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "影片 B".to_string(),
                    subtitle: None,
                    summary: None,
                    cover_media_path: None,
                    field_values: None,
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create item2");

    let map = state
        .with_db(|conn| {
            db::create_board_map(
                conn,
                &state,
                &CreateBoardMapPayload {
                    board_id: board.summary.id.clone(),
                    name: "级联导图".to_string(),
                    description: None,
                    direction: Some(BoardMapDirection::Lr),
                },
            )
        })
        .expect("create map");

    let (grp_node, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Group,
                    item_id: None,
                    parent_group_id: None,
                    label: Some("阶段一".to_string()),
                    note_text: None,
                    color: Some(Some("#6366f1".to_string())),
                    x: 0.0,
                    y: 0.0,
                    width: Some(400.0),
                    height: Some(200.0),
                    z_index: Some(0),
                },
            )
        })
        .expect("create group node");

    let (node1, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(item1.id.clone()),
                    parent_group_id: Some(Some(grp_node.id.clone())),
                    label: Some("影片 A".to_string()),
                    note_text: None,
                    color: None,
                    x: 20.0,
                    y: 50.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create node1");

    let (node2, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(item2.id.clone()),
                    parent_group_id: None,
                    label: Some("影片 B".to_string()),
                    note_text: None,
                    color: None,
                    x: 460.0,
                    y: 50.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create node2");

    let (_edge, _) = state
        .with_db(|conn| {
            db::upsert_board_map_edge(
                conn,
                &UpsertBoardMapEdgePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    source_node_id: node1.id.clone(),
                    target_node_id: node2.id.clone(),
                    edge_type: BoardMapEdgeType::Sequel,
                    label: Some("续集".to_string()),
                    animated: Some(false),
                },
            )
        })
        .expect("create edge");

    // 2. Delete group node -> child node1 survives with parent_group_id = None, item1 survives
    state
        .with_db(|conn| db::delete_board_map_node(conn, &grp_node.id))
        .expect("delete group node");
    let map_after_grp = state
        .with_db(|conn| db::get_board_map(conn, &state, &map.map.id))
        .expect("get map after group delete");
    let reloaded_node1 = map_after_grp
        .nodes
        .iter()
        .find(|n| n.id == node1.id)
        .expect("child node must survive group deletion");
    assert_eq!(reloaded_node1.parent_group_id, None);
    assert!(state
        .with_db(|conn| db::get_board_item(conn, &state, &item1.id))
        .is_ok());

    // 3. Delete board item1 -> node1 and edge referencing node1 cascade-delete, node2 survives
    state
        .with_db(|conn| db::delete_board_item(conn, &item1.id))
        .expect("delete item1");
    let map_after_item = state
        .with_db(|conn| db::get_board_map(conn, &state, &map.map.id))
        .expect("get map after item delete");
    assert!(!map_after_item.nodes.iter().any(|n| n.id == node1.id));
    assert!(map_after_item.nodes.iter().any(|n| n.id == node2.id));
    assert!(map_after_item.edges.is_empty());

    // 4. Delete board -> cascades items, maps, nodes, edges with zero orphans
    state
        .with_db(|conn| db::delete_board(conn, &board.summary.id))
        .expect("delete board");
    let (item_cnt, map_cnt, node_cnt, edge_cnt): (i64, i64, i64, i64) = state
        .with_db(|conn| {
            let ic: i64 = conn.query_row(
                "SELECT COUNT(*) FROM custom_board_items WHERE board_id = ?1",
                [&board.summary.id],
                |r| r.get(0),
            )?;
            let mc: i64 = conn.query_row(
                "SELECT COUNT(*) FROM custom_board_maps WHERE board_id = ?1",
                [&board.summary.id],
                |r| r.get(0),
            )?;
            let nc: i64 = conn.query_row(
                "SELECT COUNT(*) FROM custom_board_map_nodes WHERE map_id = ?1",
                [&map.map.id],
                |r| r.get(0),
            )?;
            let ec: i64 = conn.query_row(
                "SELECT COUNT(*) FROM custom_board_map_edges WHERE map_id = ?1",
                [&map.map.id],
                |r| r.get(0),
            )?;
            Ok((ic, mc, nc, ec))
        })
        .expect("count orphans");
    assert_eq!((item_cnt, map_cnt, node_cnt, edge_cnt), (0, 0, 0, 0));
}

#[test]
fn multi_maps_shared_item_sync_and_batch_layout_transaction() {
    let (_dir, state) = setup_state();

    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "多导图同步面板".to_string(),
                    description: None,
                    icon: None,
                    color: None,
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create board");

    let mut init_vals = HashMap::new();
    init_vals.insert("status".to_string(), json!("unwatched"));
    init_vals.insert("watch_count".to_string(), json!(0));
    let shared_item = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "共享影片节点".to_string(),
                    subtitle: None,
                    summary: None,
                    cover_media_path: None,
                    field_values: Some(init_vals),
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create shared item");

    let map_a = state
        .with_db(|conn| {
            db::create_board_map(
                conn,
                &state,
                &CreateBoardMapPayload {
                    board_id: board.summary.id.clone(),
                    name: "按上映时间线".to_string(),
                    description: None,
                    direction: Some(BoardMapDirection::Lr),
                },
            )
        })
        .expect("create map A");
    let map_b = state
        .with_db(|conn| {
            db::create_board_map(
                conn,
                &state,
                &CreateBoardMapPayload {
                    board_id: board.summary.id.clone(),
                    name: "按剧情时间线".to_string(),
                    description: None,
                    direction: Some(BoardMapDirection::Tb),
                },
            )
        })
        .expect("create map B");

    let (grp_a, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map_a.map.id.clone(),
                    node_type: BoardMapNodeType::Group,
                    item_id: None,
                    parent_group_id: None,
                    label: Some("阶段一".to_string()),
                    note_text: None,
                    color: None,
                    x: 10.0,
                    y: 10.0,
                    width: Some(360.0),
                    height: Some(220.0),
                    z_index: Some(0),
                },
            )
        })
        .expect("create grp_a");

    let (node_a, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map_a.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(shared_item.id.clone()),
                    parent_group_id: None,
                    label: Some("共享影片节点".to_string()),
                    note_text: None,
                    color: None,
                    x: 40.0,
                    y: 50.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create node_a");

    let (_node_b, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map_b.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(shared_item.id.clone()),
                    parent_group_id: None,
                    label: Some("共享影片节点".to_string()),
                    note_text: None,
                    color: None,
                    x: 80.0,
                    y: 90.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create node_b");

    // Patch status -> watched & counter +2 once
    state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: shared_item.id.clone(),
                    field_id: "status".to_string(),
                    value: Some(json!("watched")),
                    counter_delta: None,
                },
            )
        })
        .expect("patch status");
    state
        .with_db(|conn| {
            db::patch_board_item_field(
                conn,
                &state,
                &PatchBoardItemFieldPayload {
                    item_id: shared_item.id.clone(),
                    field_id: "watch_count".to_string(),
                    value: None,
                    counter_delta: Some(2),
                },
            )
        })
        .expect("patch counter");

    // Both maps and board item list immediately reflect synced values
    let loaded_a = state
        .with_db(|conn| db::get_board_map(conn, &state, &map_a.map.id))
        .expect("reload map A");
    let loaded_b = state
        .with_db(|conn| db::get_board_map(conn, &state, &map_b.map.id))
        .expect("reload map B");
    assert_eq!(
        loaded_a.items_by_id[&shared_item.id]
            .field_values
            .get("status"),
        Some(&json!("watched"))
    );
    assert_eq!(
        loaded_b.items_by_id[&shared_item.id]
            .field_values
            .get("watch_count"),
        Some(&json!(2))
    );

    let list_res = state
        .with_db(|conn| {
            db::list_board_items(
                conn,
                &state,
                &ListBoardItemsQuery {
                    board_id: board.summary.id.clone(),
                    ..Default::default()
                },
            )
        })
        .expect("list_board_items");
    assert_eq!(list_res.status_counts.get("watched"), Some(&1));

    // Batch update layout (assign node_a into grp_a + resize grp_a + save viewport)
    let laid_out = state
        .with_db(|conn| {
            db::batch_update_board_map_layout(
                conn,
                &state,
                &BatchUpdateBoardMapLayoutPayload {
                    map_id: map_a.map.id.clone(),
                    nodes: vec![
                        BoardMapNodeLayoutPatch {
                            node_id: grp_a.id.clone(),
                            x: 100.0,
                            y: 120.0,
                            width: Some(480.0),
                            height: Some(260.0),
                            parent_group_id: None,
                            z_index: Some(0),
                        },
                        BoardMapNodeLayoutPatch {
                            node_id: node_a.id.clone(),
                            x: 32.0,
                            y: 64.0,
                            width: Some(230.0),
                            height: Some(130.0),
                            parent_group_id: Some(Some(grp_a.id.clone())),
                            z_index: Some(10),
                        },
                    ],
                    viewport: Some(BoardMapViewport {
                        x: -45.5,
                        y: 18.0,
                        zoom: 0.85,
                    }),
                },
            )
        })
        .expect("batch_update_board_map_layout");

    let vp = laid_out.map.viewport.expect("viewport saved");
    assert!((vp.zoom - 0.85).abs() < 1e-6);
    let patched_node = laid_out
        .nodes
        .iter()
        .find(|n| n.id == node_a.id)
        .expect("node_a");
    assert_eq!(patched_node.parent_group_id.as_deref(), Some(grp_a.id.as_str()));
    assert!((patched_node.x - 32.0).abs() < 1e-6);

    // Clear parent_group_id back to None with explicit Some(None)
    let ungrouped = state
        .with_db(|conn| {
            db::batch_update_board_map_layout(
                conn,
                &state,
                &BatchUpdateBoardMapLayoutPayload {
                    map_id: map_a.map.id.clone(),
                    nodes: vec![BoardMapNodeLayoutPatch {
                        node_id: node_a.id.clone(),
                        x: 500.0,
                        y: 100.0,
                        width: None,
                        height: None,
                        parent_group_id: Some(None),
                        z_index: Some(10),
                    }],
                    viewport: None,
                },
            )
        })
        .expect("ungroup node_a");
    let ungrouped_node = ungrouped
        .nodes
        .iter()
        .find(|n| n.id == node_a.id)
        .expect("node_a ungrouped");
    assert_eq!(ungrouped_node.parent_group_id, None);
}

#[test]
fn export_board_markdown_mermaid_json_and_secure_png_saving() {
    let (dir, state) = setup_state();
    let export_dir = tempfile::tempdir().expect("export tempdir");

    // Store a real PNG cover image inside AppState media dir
    let png_bytes = make_png_bytes();
    let (saved_media_rel, _saved_media_abs) =
        storage::save_bytes_to_media(&state, &png_bytes, "png").expect("save cover png");

    let board = state
        .with_db(|conn| {
            db::create_board(
                conn,
                &state,
                &CreateBoardPayload {
                    name: "科幻系列观影导图".to_string(),
                    description: Some("导出验证面板".to_string()),
                    icon: Some("film".to_string()),
                    color: Some("#6366f1".to_string()),
                    template_id: Some(BoardTemplateId::Movies),
                    default_view: None,
                    fields: None,
                },
            )
        })
        .expect("create board");

    let mut vals = HashMap::new();
    vals.insert("status".to_string(), json!("watched"));
    vals.insert("watch_count".to_string(), json!(2));
    let item1 = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "银翼杀手".to_string(),
                    subtitle: Some("Blade Runner (1982)".to_string()),
                    summary: Some("赛博朋克开山之作".to_string()),
                    cover_media_path: Some(saved_media_rel.clone()),
                    field_values: Some(vals),
                    tags: Some(vec!["赛博朋克".to_string()]),
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create item1");

    let item2 = state
        .with_db(|conn| {
            db::create_board_item(
                conn,
                &state,
                &CreateBoardItemPayload {
                    board_id: board.summary.id.clone(),
                    title: "银翼杀手 2049".to_string(),
                    subtitle: Some("Blade Runner 2049 (2017)".to_string()),
                    summary: None,
                    cover_media_path: None,
                    field_values: None,
                    tags: None,
                    linked_knowledge_ids: None,
                    pinned: None,
                    favorite: None,
                    sort_order: None,
                },
            )
        })
        .expect("create item2");

    let map = state
        .with_db(|conn| {
            db::create_board_map(
                conn,
                &state,
                &CreateBoardMapPayload {
                    board_id: board.summary.id.clone(),
                    name: "银翼杀手观看路线".to_string(),
                    description: Some("按上映顺序观影".to_string()),
                    direction: Some(BoardMapDirection::Lr),
                },
            )
        })
        .expect("create map");

    let (grp, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Group,
                    item_id: None,
                    parent_group_id: None,
                    label: Some("正传主线".to_string()),
                    note_text: None,
                    color: Some(Some("#6366f1".to_string())),
                    x: 0.0,
                    y: 0.0,
                    width: Some(500.0),
                    height: Some(220.0),
                    z_index: Some(0),
                },
            )
        })
        .expect("create group");

    let (n1, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(item1.id.clone()),
                    parent_group_id: Some(Some(grp.id.clone())),
                    label: Some("银翼杀手".to_string()),
                    note_text: None,
                    color: None,
                    x: 20.0,
                    y: 60.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create n1");

    let (n2, _) = state
        .with_db(|conn| {
            db::upsert_board_map_node(
                conn,
                &UpsertBoardMapNodePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    node_type: BoardMapNodeType::Item,
                    item_id: Some(item2.id.clone()),
                    parent_group_id: Some(Some(grp.id.clone())),
                    label: Some("银翼杀手 2049".to_string()),
                    note_text: None,
                    color: None,
                    x: 280.0,
                    y: 60.0,
                    width: Some(220.0),
                    height: Some(120.0),
                    z_index: Some(10),
                },
            )
        })
        .expect("create n2");

    let (_edge, _) = state
        .with_db(|conn| {
            db::upsert_board_map_edge(
                conn,
                &UpsertBoardMapEdgePayload {
                    id: None,
                    map_id: map.map.id.clone(),
                    source_node_id: n1.id.clone(),
                    target_node_id: n2.id.clone(),
                    edge_type: BoardMapEdgeType::Sequel,
                    label: Some("30 年后正统续集".to_string()),
                    animated: Some(false),
                },
            )
        })
        .expect("create edge");

    let (b_detail, b_items, b_maps) = state
        .with_db(|conn| db::load_board_export_bundle(conn, &state, &board.summary.id))
        .expect("load_board_export_bundle");

    // 1. Export Markdown to explicit file
    let md_target = export_dir.path().join("sci-fi-board.md");
    let md_res = storage::export_board_package(
        &state,
        &b_detail,
        &b_items,
        &b_maps,
        ExportFormat::Markdown,
        Some(md_target.to_str().expect("utf8 path")),
    )
    .expect("export Markdown");
    assert!(md_target.exists());
    assert!(md_res.content.contains("# 科幻系列观影导图"));
    assert!(md_res.content.contains("```mermaid\nflowchart LR"));
    assert!(md_res.content.contains("subgraph"));
    assert!(md_res.content.contains("30 年后正统续集"));
    assert!(md_res.content.contains("#### 关系清单"));
    assert!(md_res.content.contains("sci-fi-board_media/"));
    // Zero local absolute path leakage
    let data_dir_str = dir.path().to_string_lossy();
    assert!(
        !md_res.content.contains(data_dir_str.as_ref()),
        "Markdown export must not leak local absolute data_dir path"
    );
    assert!(export_dir.path().join("sci-fi-board_media").exists());

    // Re-exporting to existing file MUST fail (no overwrite)
    let overwrite_err = storage::export_board_package(
        &state,
        &b_detail,
        &b_items,
        &b_maps,
        ExportFormat::Markdown,
        Some(md_target.to_str().expect("utf8 path")),
    )
    .expect_err("overwriting existing export file must fail");
    assert_eq!(overwrite_err.code, ErrorCode::Conflict);

    // 2. Export JSON to directory
    let json_res = storage::export_board_package(
        &state,
        &b_detail,
        &b_items,
        &b_maps,
        ExportFormat::Json,
        Some(export_dir.path().to_str().expect("utf8 dir")),
    )
    .expect("export JSON");
    let written_json_path = json_res.written_path.expect("written_path");
    assert!(Path::new(&written_json_path).exists());
    let parsed_json: Value = serde_json::from_str(&json_res.content).expect("valid JSON");
    assert_eq!(parsed_json["schemaVersion"].as_str(), Some("1.0"));
    assert_eq!(parsed_json["source"].as_str(), Some("OrigiCue-Desktop"));
    assert!(!json_res.content.contains(data_dir_str.as_ref()));

    // 3. save_board_map_png_file security & magic header checks
    let png_data_url = format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(&png_bytes)
    );
    let png_target = export_dir.path().join("blade-runner-map.png");
    let png_saved = storage::save_board_map_png_file(
        &png_data_url,
        png_target.to_str().expect("utf8 png path"),
    )
    .expect("save valid png");
    assert_eq!(png_saved.size_bytes, png_bytes.len() as u64);
    assert_eq!(std::fs::read(&png_target).expect("read png"), png_bytes);

    // Overwrite existing PNG -> Conflict
    let png_overwrite_err = storage::save_board_map_png_file(
        &png_data_url,
        png_target.to_str().expect("utf8 png path"),
    )
    .expect_err("must not overwrite existing PNG");
    assert_eq!(png_overwrite_err.code, ErrorCode::Conflict);

    // Fake non-PNG payload -> ValidationError
    let fake_b64 = BASE64_STANDARD.encode(b"<html>not a png</html>");
    let fake_target = export_dir.path().join("fake.png");
    let fake_err = storage::save_board_map_png_file(
        &fake_b64,
        fake_target.to_str().expect("utf8 path"),
    )
    .expect_err("non-PNG magic bytes must be rejected");
    assert_eq!(fake_err.code, ErrorCode::ValidationError);
    assert!(!fake_target.exists());

    // Path traversal `..` & non-.png extension must be rejected
    let traversal_path = format!("{}\\..\\evil.png", export_dir.path().display());
    let traversal_err = storage::save_board_map_png_file(&png_data_url, &traversal_path)
        .expect_err("traversal must be rejected");
    assert!(
        matches!(
            traversal_err.code,
            ErrorCode::StorageError | ErrorCode::ValidationError
        ),
        "unexpected error code for traversal: {:?}",
        traversal_err.code
    );
    let bad_ext_path = export_dir.path().join("map.exe");
    assert_eq!(
        storage::save_board_map_png_file(
            &png_data_url,
            bad_ext_path.to_str().expect("utf8 path")
        )
        .expect_err("non-.png extension must be rejected")
        .code,
        ErrorCode::ValidationError
    );
}
