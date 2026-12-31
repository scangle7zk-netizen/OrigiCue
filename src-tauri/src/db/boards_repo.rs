//! SQLite repository for Custom Boards, Items, Multi-Maps, Canvas Nodes/Edges,
//! built-in templates, and transactional AI-generated map application.
//! Owned by `rust-core`.

use std::collections::{HashMap, HashSet};

use reqwest::Url;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::error::{AppError, AppResult};
use crate::models::{
    ApplyGeneratedBoardMapPayload, BatchUpdateBoardMapLayoutPayload, BoardDetail, BoardFieldDef,
    BoardFieldType, BoardItem, BoardItemListResult, BoardItemSortBy, BoardMapDetail,
    BoardMapDirection, BoardMapEdge, BoardMapEdgeType, BoardMapNode, BoardMapNodeType,
    BoardMapSummary, BoardMapViewport, BoardSelectOption, BoardSummary, BoardTemplate,
    BoardTemplateId, BoardViewMode, CreateBoardItemPayload, CreateBoardMapPayload,
    CreateBoardPayload, LinkBoardItemKnowledgePayload, ListBoardItemsQuery, ListBoardsQuery,
    PatchBoardItemFieldPayload, UpdateBoardItemPayload, UpdateBoardMapPayload, UpdateBoardPayload,
    UpsertBoardMapEdgePayload, UpsertBoardMapNodePayload,
};
use crate::state::AppState;
use crate::storage;

use super::{
    board_map_direction_to_str, board_map_edge_type_to_str, board_map_node_type_to_str,
    board_template_id_to_str, board_view_mode_to_str, escape_like_pattern, new_id, now_rfc3339,
    parse_board_map_direction, parse_board_map_edge_type, parse_board_map_node_type,
    parse_board_template_id, parse_board_view_mode, parse_string_vec_json, sanitize_tags,
};

const MAX_BOARD_FIELDS: usize = 32;
const DEFAULT_BOARD_ITEMS_LIMIT: u32 = 200;
const MAX_BOARD_ITEMS_LIMIT: u32 = 10_000;

// --- Built-in Board Templates (5 presets) ---

fn select_opt(value: &str, label: &str, color: &str) -> BoardSelectOption {
    BoardSelectOption {
        value: value.to_string(),
        label: label.to_string(),
        color: color.to_string(),
    }
}

/// Returns the 5 built-in DIY board templates (`movies`, `anime`, `books`, `games`, `blank`).
pub fn builtin_board_templates() -> Vec<BoardTemplate> {
    vec![
        BoardTemplate {
            id: BoardTemplateId::Movies,
            name: "电影观影记录".to_string(),
            description: "追踪想看与已看电影、重温遍数、五星评分、导演年份与系列观影路线导图。".to_string(),
            icon: "film".to_string(),
            color: "#6366f1".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                BoardFieldDef {
                    id: "status".to_string(),
                    name: "观影状态".to_string(),
                    field_type: BoardFieldType::Select,
                    options: vec![
                        select_opt("unwatched", "未看", "#64748b"),
                        select_opt("wishlist", "想看", "#f59e0b"),
                        select_opt("watching", "在看", "#3b82f6"),
                        select_opt("watched", "已看", "#10b981"),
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
                    counter_max: None,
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
                    name: "类型标签".to_string(),
                    field_type: BoardFieldType::Multiselect,
                    options: vec![
                        select_opt("科幻", "科幻", "#3b82f6"),
                        select_opt("奇幻", "奇幻", "#8b5cf6"),
                        select_opt("悬疑", "悬疑", "#f59e0b"),
                        select_opt("动作", "动作", "#ef4444"),
                        select_opt("剧情", "剧情", "#10b981"),
                        select_opt("动画", "动画", "#ec4899"),
                        select_opt("纪录片", "纪录片", "#06b6d4"),
                    ],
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
                    id: "director_year".to_string(),
                    name: "导演 / 年份".to_string(),
                    field_type: BoardFieldType::Text,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("例如：彼得·杰克逊 / 2001".to_string()),
                    show_on_card: true,
                    sort_order: 60,
                },
                BoardFieldDef {
                    id: "review".to_string(),
                    name: "短评".to_string(),
                    field_type: BoardFieldType::Textarea,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("记录观影感受、经典台词或镜头亮点...".to_string()),
                    show_on_card: false,
                    sort_order: 70,
                },
                BoardFieldDef {
                    id: "reference_url".to_string(),
                    name: "资料链接".to_string(),
                    field_type: BoardFieldType::Url,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("https://movie.douban.com/...".to_string()),
                    show_on_card: false,
                    sort_order: 80,
                },
            ],
        },
        BoardTemplate {
            id: BoardTemplateId::Anime,
            name: "追番剧集进度".to_string(),
            description: "管理追番状态、已看集数计数、十分制评分、季度制作社与多季续作关系导图。".to_string(),
            icon: "tv".to_string(),
            color: "#ec4899".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                BoardFieldDef {
                    id: "status".to_string(),
                    name: "追番状态".to_string(),
                    field_type: BoardFieldType::Select,
                    options: vec![
                        select_opt("planned", "计划追", "#f59e0b"),
                        select_opt("watching", "追更中", "#3b82f6"),
                        select_opt("completed", "已看完", "#10b981"),
                        select_opt("on_hold", "搁置", "#64748b"),
                        select_opt("dropped", "弃番", "#ef4444"),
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
                    id: "episodes".to_string(),
                    name: "已看集数".to_string(),
                    field_type: BoardFieldType::Counter,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: true,
                    counter_unit: Some("集".to_string()),
                    counter_max: Some(24),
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
                    rating_max: Some(10),
                    placeholder: None,
                    show_on_card: true,
                    sort_order: 30,
                },
                BoardFieldDef {
                    id: "genres".to_string(),
                    name: "题材".to_string(),
                    field_type: BoardFieldType::Multiselect,
                    options: vec![
                        select_opt("热血", "热血", "#ef4444"),
                        select_opt("科幻", "科幻", "#3b82f6"),
                        select_opt("奇幻", "奇幻", "#8b5cf6"),
                        select_opt("悬疑", "悬疑", "#f59e0b"),
                        select_opt("日常", "日常", "#10b981"),
                        select_opt("机甲", "机甲", "#06b6d4"),
                    ],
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
                    id: "season".to_string(),
                    name: "季度 / 制作社".to_string(),
                    field_type: BoardFieldType::Text,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("例如：2025年冬 / 京都动画".to_string()),
                    show_on_card: true,
                    sort_order: 50,
                },
                BoardFieldDef {
                    id: "notes".to_string(),
                    name: "追番笔记".to_string(),
                    field_type: BoardFieldType::Textarea,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("记录名场面、声优表现或剧情伏笔...".to_string()),
                    show_on_card: false,
                    sort_order: 60,
                },
            ],
        },
        BoardTemplate {
            id: BoardTemplateId::Books,
            name: "阅读书单笔记".to_string(),
            description: "整理阅读状态、章节进度、作者分类、读完日期与知识脉络主题导图。".to_string(),
            icon: "book-open".to_string(),
            color: "#10b981".to_string(),
            default_view: BoardViewMode::Table,
            fields: vec![
                BoardFieldDef {
                    id: "status".to_string(),
                    name: "阅读状态".to_string(),
                    field_type: BoardFieldType::Select,
                    options: vec![
                        select_opt("unread", "未读", "#64748b"),
                        select_opt("wishlist", "想读", "#f59e0b"),
                        select_opt("reading", "在读", "#3b82f6"),
                        select_opt("finished", "已读", "#10b981"),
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
                    id: "chapters".to_string(),
                    name: "已读章节".to_string(),
                    field_type: BoardFieldType::Counter,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: true,
                    counter_unit: Some("章".to_string()),
                    counter_max: None,
                    rating_max: None,
                    placeholder: None,
                    show_on_card: true,
                    sort_order: 20,
                },
                BoardFieldDef {
                    id: "rating".to_string(),
                    name: "推荐指数".to_string(),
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
                    id: "author".to_string(),
                    name: "作者 / 出版社".to_string(),
                    field_type: BoardFieldType::Text,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("例如：马丁·克莱普曼 / O'Reilly".to_string()),
                    show_on_card: true,
                    sort_order: 40,
                },
                BoardFieldDef {
                    id: "topics".to_string(),
                    name: "主题领域".to_string(),
                    field_type: BoardFieldType::Multiselect,
                    options: vec![
                        select_opt("技术", "技术", "#3b82f6"),
                        select_opt("产品", "产品", "#f59e0b"),
                        select_opt("设计", "设计", "#ec4899"),
                        select_opt("科幻", "科幻", "#8b5cf6"),
                        select_opt("历史", "历史", "#10b981"),
                        select_opt("心理", "心理", "#06b6d4"),
                    ],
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
                    id: "finished_date".to_string(),
                    name: "读完日期".to_string(),
                    field_type: BoardFieldType::Date,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: None,
                    show_on_card: false,
                    sort_order: 60,
                },
                BoardFieldDef {
                    id: "takeaways".to_string(),
                    name: "核心收获".to_string(),
                    field_type: BoardFieldType::Textarea,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("提炼全书核心观点与金句摘录...".to_string()),
                    show_on_card: false,
                    sort_order: 70,
                },
            ],
        },
        BoardTemplate {
            id: BoardTemplateId::Games,
            name: "游戏通关记录".to_string(),
            description: "跟踪游戏库积灰、通关与全成就状态、游玩时长、平台分布与系列时间线导图。".to_string(),
            icon: "gamepad-2".to_string(),
            color: "#8b5cf6".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                BoardFieldDef {
                    id: "status".to_string(),
                    name: "游玩状态".to_string(),
                    field_type: BoardFieldType::Select,
                    options: vec![
                        select_opt("backlog", "积灰", "#64748b"),
                        select_opt("playing", "游玩中", "#3b82f6"),
                        select_opt("completed", "已通关", "#10b981"),
                        select_opt("platinum", "全成就", "#f59e0b"),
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
                    id: "play_hours".to_string(),
                    name: "游玩时长".to_string(),
                    field_type: BoardFieldType::Counter,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: true,
                    counter_unit: Some("小时".to_string()),
                    counter_max: None,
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
                    rating_max: Some(10),
                    placeholder: None,
                    show_on_card: true,
                    sort_order: 30,
                },
                BoardFieldDef {
                    id: "platform".to_string(),
                    name: "平台".to_string(),
                    field_type: BoardFieldType::Multiselect,
                    options: vec![
                        select_opt("PC", "PC", "#3b82f6"),
                        select_opt("PS5", "PS5", "#6366f1"),
                        select_opt("Switch", "Switch", "#ef4444"),
                        select_opt("Xbox", "Xbox", "#10b981"),
                        select_opt("SteamDeck", "SteamDeck", "#06b6d4"),
                    ],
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
                    id: "developer_year".to_string(),
                    name: "开发商 / 年份".to_string(),
                    field_type: BoardFieldType::Text,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("例如：FromSoftware / 2022".to_string()),
                    show_on_card: true,
                    sort_order: 50,
                },
                BoardFieldDef {
                    id: "notes".to_string(),
                    name: "通关感想".to_string(),
                    field_type: BoardFieldType::Textarea,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("记录构筑流派、BOSS 体验或剧情评价...".to_string()),
                    show_on_card: false,
                    sort_order: 60,
                },
            ],
        },
        BoardTemplate {
            id: BoardTemplateId::Blank,
            name: "空白自定义面板".to_string(),
            description: "从最简状态与备注字段起步，自由增删字段与导图，适合任意个人专题记录。".to_string(),
            icon: "layout-grid".to_string(),
            color: "#06b6d4".to_string(),
            default_view: BoardViewMode::Cards,
            fields: vec![
                BoardFieldDef {
                    id: "status".to_string(),
                    name: "状态".to_string(),
                    field_type: BoardFieldType::Select,
                    options: vec![
                        select_opt("todo", "待开始", "#64748b"),
                        select_opt("doing", "进行中", "#3b82f6"),
                        select_opt("done", "已完成", "#10b981"),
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
                    id: "notes".to_string(),
                    name: "备注".to_string(),
                    field_type: BoardFieldType::Textarea,
                    options: Vec::new(),
                    is_primary_status: false,
                    is_primary_counter: false,
                    counter_unit: None,
                    counter_max: None,
                    rating_max: None,
                    placeholder: Some("输入补充说明...".to_string()),
                    show_on_card: true,
                    sort_order: 20,
                },
            ],
        },
    ]
}

fn find_template(id: BoardTemplateId) -> BoardTemplate {
    builtin_board_templates()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| builtin_board_templates().pop().expect("blank template"))
}

// --- Validation Helpers ---

fn validate_and_normalize_fields(fields: &[BoardFieldDef]) -> AppResult<Vec<BoardFieldDef>> {
    if fields.len() > MAX_BOARD_FIELDS {
        return Err(AppError::validation(format!(
            "单个面板最多支持 {MAX_BOARD_FIELDS} 个自定义字段。"
        )));
    }

    let mut seen_ids = HashSet::new();
    let mut has_primary_status = false;
    let mut has_primary_counter = false;
    let mut normalized = Vec::with_capacity(fields.len());

    for (idx, field) in fields.iter().enumerate() {
        let id = field.id.trim();
        let name = field.name.trim();
        if id.is_empty() || id.chars().count() > 64 || id.chars().any(char::is_control) {
            return Err(AppError::validation("自定义字段 ID 不能为空且不能包含控制字符。"));
        }
        if name.is_empty() || name.chars().count() > 64 {
            return Err(AppError::validation("自定义字段名称不能为空且不能超过 64 个字符。"));
        }
        if !seen_ids.insert(id.to_string()) {
            return Err(AppError::validation(format!("自定义字段 ID「{id}」重复。")));
        }

        let is_primary_status = if field.field_type == BoardFieldType::Select
            && field.is_primary_status
            && !has_primary_status
        {
            has_primary_status = true;
            true
        } else {
            false
        };

        let is_primary_counter = if field.field_type == BoardFieldType::Counter
            && field.is_primary_counter
            && !has_primary_counter
        {
            has_primary_counter = true;
            true
        } else {
            false
        };

        let rating_max = if field.field_type == BoardFieldType::Rating {
            match field.rating_max {
                Some(10) => Some(10),
                _ => Some(5),
            }
        } else {
            None
        };

        let options: Vec<BoardSelectOption> = field
            .options
            .iter()
            .filter_map(|opt| {
                let val = opt.value.trim();
                let label = opt.label.trim();
                if val.is_empty() && label.is_empty() {
                    return None;
                }
                let final_val = if val.is_empty() { label } else { val };
                let final_label = if label.is_empty() { val } else { label };
                let color = if opt.color.trim().is_empty() {
                    "#64748b"
                } else {
                    opt.color.trim()
                };
                Some(BoardSelectOption {
                    value: final_val.to_string(),
                    label: final_label.to_string(),
                    color: color.to_string(),
                })
            })
            .collect();

        let sort_order = if field.sort_order == 0 {
            i32::try_from((idx + 1) * 10).unwrap_or(i32::MAX)
        } else {
            field.sort_order
        };

        normalized.push(BoardFieldDef {
            id: id.to_string(),
            name: name.to_string(),
            field_type: field.field_type,
            options,
            is_primary_status,
            is_primary_counter,
            counter_unit: field
                .counter_unit
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(16).collect()),
            counter_max: field.counter_max,
            rating_max,
            placeholder: field
                .placeholder
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(120).collect()),
            show_on_card: field.show_on_card,
            sort_order,
        });
    }

    normalized.sort_by_key(|f| f.sort_order);
    Ok(normalized)
}

fn validate_http_field_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.len() > 2048 || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::validation("链接字段格式无效，不能包含空格或控制字符。"));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::validation("链接字段格式无效，仅支持 http:// 或 https:// 网址。"))?;
    match parsed.scheme() {
        "http" | "https" if parsed.host_str().is_some() => Ok(parsed.as_str().to_string()),
        _ => Err(AppError::validation(
            "出于安全限制，链接字段仅支持 http:// 或 https:// 协议。",
        )),
    }
}

fn parse_non_negative_i64(val: &serde_json::Value) -> AppResult<i64> {
    if let Some(i) = val.as_i64() {
        return Ok(i);
    }
    if let Some(u) = val.as_u64() {
        return Ok(i64::try_from(u).unwrap_or(i64::MAX));
    }
    if let Some(f) = val.as_f64() {
        if f.is_finite() {
            return Ok(f.round() as i64);
        }
    }
    if let Some(s) = val.as_str() {
        if let Ok(parsed) = s.trim().parse::<i64>() {
            return Ok(parsed);
        }
    }
    Err(AppError::validation("计数器或评分字段需要有效的数值。"))
}

fn clamp_counter(raw: i64, max: Option<u32>) -> i64 {
    let non_neg = raw.max(0);
    match max {
        Some(limit) => non_neg.min(i64::from(limit)),
        None => non_neg,
    }
}

fn sanitize_single_field_value(
    def: &BoardFieldDef,
    raw: &serde_json::Value,
) -> AppResult<Option<serde_json::Value>> {
    if raw.is_null() {
        return Ok(None);
    }

    match def.field_type {
        BoardFieldType::Select | BoardFieldType::Date | BoardFieldType::Text | BoardFieldType::Textarea => {
            let text = raw
                .as_str()
                .ok_or_else(|| AppError::validation(format!("字段「{}」需要文本值。", def.name)))?;
            let cleaned = if def.field_type == BoardFieldType::Textarea {
                text.to_string()
            } else {
                text.trim().to_string()
            };
            if cleaned.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(serde_json::Value::String(cleaned)))
            }
        }
        BoardFieldType::Url => {
            let text = raw
                .as_str()
                .ok_or_else(|| AppError::validation(format!("链接字段「{}」需要文本网址。", def.name)))?;
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                let valid = validate_http_field_url(trimmed)?;
                Ok(Some(serde_json::Value::String(valid)))
            }
        }
        BoardFieldType::Counter => {
            let num = clamp_counter(parse_non_negative_i64(raw)?, def.counter_max);
            Ok(Some(serde_json::Value::Number(num.into())))
        }
        BoardFieldType::Rating => {
            let max_rating = i64::from(def.rating_max.unwrap_or(5));
            let val_f64 = if let Some(f) = raw.as_f64() {
                f
            } else if let Some(s) = raw.as_str() {
                s.trim().parse::<f64>().map_err(|_| {
                    AppError::validation(format!("评分字段「{}」需要有效数值。", def.name))
                })?
            } else {
                return Err(AppError::validation(format!(
                    "评分字段「{}」需要有效数值。",
                    def.name
                )));
            };
            if !val_f64.is_finite() {
                return Err(AppError::validation("评分数值非法。"));
            }
            let clamped = val_f64.clamp(0.0, max_rating as f64);
            // Store integer when whole number for clean JSON, otherwise 1 decimal
            if (clamped - clamped.round()).abs() < 1e-6 {
                Ok(Some(serde_json::Value::Number((clamped.round() as i64).into())))
            } else {
                let rounded = (clamped * 10.0).round() / 10.0;
                Ok(serde_json::Number::from_f64(rounded).map(serde_json::Value::Number))
            }
        }
        BoardFieldType::Multiselect => {
            let arr = raw.as_array().ok_or_else(|| {
                AppError::validation(format!("多选字段「{}」需要字符串数组。", def.name))
            })?;
            let mut items = Vec::new();
            for entry in arr {
                if let Some(s) = entry.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty()
                        && !items
                            .iter()
                            .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
                    {
                        items.push(trimmed.to_string());
                    }
                }
            }
            if items.is_empty() {
                Ok(None)
            } else {
                Ok(Some(serde_json::Value::Array(
                    items.into_iter().map(serde_json::Value::String).collect(),
                )))
            }
        }
    }
}

fn sanitize_field_values_map(
    fields: &[BoardFieldDef],
    raw_map: &HashMap<String, serde_json::Value>,
) -> AppResult<HashMap<String, serde_json::Value>> {
    let defs_by_id: HashMap<&str, &BoardFieldDef> =
        fields.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut cleaned = HashMap::new();

    for (key, val) in raw_map {
        let trimmed_key = key.trim();
        if trimmed_key.is_empty() || val.is_null() {
            continue;
        }
        if let Some(def) = defs_by_id.get(trimmed_key) {
            if let Some(norm) = sanitize_single_field_value(def, val)? {
                cleaned.insert(trimmed_key.to_string(), norm);
            }
        } else {
            // Preserve unknown legacy keys safely unless empty
            cleaned.insert(trimmed_key.to_string(), val.clone());
        }
    }

    Ok(cleaned)
}

fn validate_optional_cover_path(state: &AppState, raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    storage::resolve_media_path(state, trimmed)?;
    Ok(Some(trimmed.replace('\\', "/")))
}

fn validate_finite(val: f64, label: &str) -> AppResult<f64> {
    if !val.is_finite() {
        return Err(AppError::validation(format!("{label} 数值非法。")));
    }
    Ok(val)
}

fn validate_viewport(vp: &BoardMapViewport) -> AppResult<()> {
    validate_finite(vp.x, "视口 X 坐标")?;
    validate_finite(vp.y, "视口 Y 坐标")?;
    validate_finite(vp.zoom, "视口缩放比例")?;
    if vp.zoom <= 0.0 || vp.zoom > 10.0 {
        return Err(AppError::validation("视口缩放比例必须在 (0, 10] 范围内。"));
    }
    Ok(())
}

// --- Row Mappers ---

fn map_board_summary_row(row: &Row<'_>) -> rusqlite::Result<BoardSummary> {
    let template_raw: Option<String> = row.get(5)?;
    let view_raw: String = row.get(6)?;
    let fields_raw: String = row.get(7)?;
    let sort_i64: i64 = row.get(8)?;
    let item_count_i64: i64 = row.get(9)?;
    let map_count_i64: i64 = row.get(10)?;

    let fields = serde_json::from_str::<Vec<BoardFieldDef>>(&fields_raw).unwrap_or_default();

    Ok(BoardSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        icon: row.get(3)?,
        color: row.get(4)?,
        template_id: template_raw.as_deref().and_then(parse_board_template_id),
        default_view: parse_board_view_mode(&view_raw),
        fields,
        item_count: u32::try_from(item_count_i64).unwrap_or(0),
        map_count: u32::try_from(map_count_i64).unwrap_or(0),
        sort_order: i32::try_from(sort_i64).unwrap_or(0),
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn map_board_item_row(state: &AppState, row: &Row<'_>) -> rusqlite::Result<BoardItem> {
    let cover_rel: Option<String> = row.get(5)?;
    let field_values_raw: String = row.get(6)?;
    let tags_raw: String = row.get(7)?;
    let linked_raw: String = row.get(8)?;
    let pinned_int: i64 = row.get(9)?;
    let favorite_int: i64 = row.get(10)?;
    let sort_i64: i64 = row.get(11)?;

    let cover_abs = storage::resolve_optional_media_abs_string(state, cover_rel.as_deref());
    let field_values =
        serde_json::from_str::<HashMap<String, serde_json::Value>>(&field_values_raw)
            .unwrap_or_default();

    Ok(BoardItem {
        id: row.get(0)?,
        board_id: row.get(1)?,
        title: row.get(2)?,
        subtitle: row.get(3)?,
        summary: row.get(4)?,
        cover_media_path: cover_rel,
        cover_media_absolute_path: cover_abs,
        field_values,
        tags: parse_string_vec_json(&tags_raw),
        linked_knowledge_ids: parse_string_vec_json(&linked_raw),
        pinned: pinned_int != 0,
        favorite: favorite_int != 0,
        sort_order: i32::try_from(sort_i64).unwrap_or(0),
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_board_map_summary_row(row: &Row<'_>) -> rusqlite::Result<BoardMapSummary> {
    let dir_raw: String = row.get(4)?;
    let viewport_raw: Option<String> = row.get(5)?;
    let sort_i64: i64 = row.get(6)?;
    let node_count_i64: i64 = row.get(7)?;
    let edge_count_i64: i64 = row.get(8)?;

    let viewport = viewport_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<BoardMapViewport>(s).ok());

    Ok(BoardMapSummary {
        id: row.get(0)?,
        board_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        direction: parse_board_map_direction(&dir_raw),
        viewport,
        node_count: u32::try_from(node_count_i64).unwrap_or(0),
        edge_count: u32::try_from(edge_count_i64).unwrap_or(0),
        sort_order: i32::try_from(sort_i64).unwrap_or(0),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

fn map_board_map_node_row(row: &Row<'_>) -> rusqlite::Result<BoardMapNode> {
    let node_type_raw: String = row.get(2)?;
    let z_i64: i64 = row.get(11)?;
    Ok(BoardMapNode {
        id: row.get(0)?,
        map_id: row.get(1)?,
        node_type: parse_board_map_node_type(&node_type_raw),
        item_id: row.get(3)?,
        parent_group_id: row.get(4)?,
        label: row.get(5)?,
        note_text: row.get(6)?,
        color: row.get(7)?,
        x: row.get(8)?,
        y: row.get(9)?,
        width: row.get(10)?,
        height: row.get(12)?,
        z_index: i32::try_from(z_i64).unwrap_or(0),
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

fn map_board_map_edge_row(row: &Row<'_>) -> rusqlite::Result<BoardMapEdge> {
    let edge_type_raw: String = row.get(4)?;
    let animated_int: i64 = row.get(6)?;
    Ok(BoardMapEdge {
        id: row.get(0)?,
        map_id: row.get(1)?,
        source_node_id: row.get(2)?,
        target_node_id: row.get(3)?,
        edge_type: parse_board_map_edge_type(&edge_type_raw),
        label: row.get(5)?,
        animated: animated_int != 0,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn touch_board_updated_at(conn: &Connection, board_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE custom_boards SET updated_at = ?2 WHERE id = ?1",
        params![board_id, now_rfc3339()],
    )?;
    Ok(())
}

fn touch_map_updated_at(conn: &Connection, map_id: &str) -> AppResult<()> {
    let now = now_rfc3339();
    conn.execute(
        "UPDATE custom_board_maps SET updated_at = ?2 WHERE id = ?1",
        params![map_id, now],
    )?;
    let board_id_opt: Option<String> = conn
        .query_row(
            "SELECT board_id FROM custom_board_maps WHERE id = ?1",
            params![map_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(board_id) = board_id_opt {
        touch_board_updated_at(conn, &board_id)?;
    }
    Ok(())
}

// --- Boards CRUD ---

/// Lists all custom boards ordered by `sort_order ASC, updated_at DESC`.
pub fn list_boards(
    conn: &Connection,
    query: Option<&ListBoardsQuery>,
) -> AppResult<Vec<BoardSummary>> {
    let mut sql = String::from(
        "SELECT
            b.id,
            b.name,
            b.description,
            b.icon,
            b.color,
            b.template_id,
            b.default_view,
            b.fields_json,
            b.sort_order,
            (SELECT COUNT(*) FROM custom_board_items i WHERE i.board_id = b.id) AS item_count,
            (SELECT COUNT(*) FROM custom_board_maps m WHERE m.board_id = b.id) AS map_count,
            b.created_at,
            b.updated_at
         FROM custom_boards b
         WHERE 1 = 1",
    );
    let mut binds: Vec<Value> = Vec::new();

    if let Some(keyword) = query
        .and_then(|q| q.q.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pattern = escape_like_pattern(keyword);
        sql.push_str(
            " AND (b.name LIKE ? ESCAPE '\\' COLLATE NOCASE
                   OR b.description LIKE ? ESCAPE '\\' COLLATE NOCASE)",
        );
        binds.push(Value::Text(pattern.clone()));
        binds.push(Value::Text(pattern));
    }

    sql.push_str(" ORDER BY b.sort_order ASC, b.updated_at DESC, b.created_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(binds.iter()), map_board_summary_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

/// Loads a single `BoardDetail` including its field schema and all `BoardMapSummary` records.
/// Exported with `(conn, state, id)` signature for cross-module `rust-providers` callers.
pub fn get_board(conn: &Connection, _state: &AppState, id: &str) -> AppResult<BoardDetail> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("面板 ID 不能为空。"));
    }

    let summary_opt = conn
        .query_row(
            "SELECT
                b.id,
                b.name,
                b.description,
                b.icon,
                b.color,
                b.template_id,
                b.default_view,
                b.fields_json,
                b.sort_order,
                (SELECT COUNT(*) FROM custom_board_items i WHERE i.board_id = b.id) AS item_count,
                (SELECT COUNT(*) FROM custom_board_maps m WHERE m.board_id = b.id) AS map_count,
                b.created_at,
                b.updated_at
             FROM custom_boards b
             WHERE b.id = ?1",
            params![trimmed],
            map_board_summary_row,
        )
        .optional()?;

    let Some(summary) = summary_opt else {
        return Err(AppError::not_found("未找到指定的自定义面板。"));
    };

    let maps = list_board_maps(conn, &summary.id)?;
    Ok(BoardDetail { summary, maps })
}

/// Creates a new custom board (optionally inheriting fields/defaults from a built-in template).
pub fn create_board(
    conn: &Connection,
    state: &AppState,
    payload: &CreateBoardPayload,
) -> AppResult<BoardDetail> {
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(AppError::validation("面板名称不能为空且不能超过 100 个字符。"));
    }

    let template_opt = payload.template_id.map(find_template);
    let description = payload
        .description
        .as_deref()
        .map(str::trim)
        .map(String::from)
        .unwrap_or_else(|| {
            template_opt
                .as_ref()
                .map(|t| t.description.clone())
                .unwrap_or_default()
        });
    let icon = payload
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            template_opt
                .as_ref()
                .map(|t| t.icon.clone())
                .unwrap_or_else(|| "layout-grid".to_string())
        });
    let color = payload
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            template_opt
                .as_ref()
                .map(|t| t.color.clone())
                .unwrap_or_else(|| "#6366f1".to_string())
        });
    let default_view = payload.default_view.unwrap_or_else(|| {
        template_opt
            .as_ref()
            .map_or(BoardViewMode::Cards, |t| t.default_view)
    });

    let raw_fields = match payload.fields.as_deref() {
        Some(custom) => custom.to_vec(),
        None => template_opt
            .as_ref()
            .map(|t| t.fields.clone())
            .unwrap_or_default(),
    };
    let fields = validate_and_normalize_fields(&raw_fields)?;
    let fields_json = serde_json::to_string(&fields)?;

    let max_sort: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), 0) FROM custom_boards",
        [],
        |row| row.get(0),
    )?;
    let sort_order = max_sort + 10;

    let id = new_id("board");
    let now = now_rfc3339();
    let template_str = payload.template_id.map(board_template_id_to_str);

    conn.execute(
        "INSERT INTO custom_boards (
            id, name, description, icon, color, template_id, default_view,
            fields_json, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            name,
            description,
            icon,
            color,
            template_str,
            board_view_mode_to_str(default_view),
            fields_json,
            sort_order,
            now,
            now,
        ],
    )?;

    get_board(conn, state, &id)
}

/// Updates an existing custom board's metadata, default view, or field schema.
pub fn update_board(
    conn: &Connection,
    state: &AppState,
    id: &str,
    payload: &UpdateBoardPayload,
) -> AppResult<BoardDetail> {
    let existing = get_board(conn, state, id)?;
    let board_id = existing.summary.id.clone();

    let name = match payload.name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 100 {
                return Err(AppError::validation("面板名称不能为空且不能超过 100 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.summary.name,
    };
    let description = payload
        .description
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.summary.description);
    let icon = payload
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or(existing.summary.icon);
    let color = payload
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or(existing.summary.color);
    let default_view = payload.default_view.unwrap_or(existing.summary.default_view);
    let fields = match payload.fields.as_deref() {
        Some(raw) => validate_and_normalize_fields(raw)?,
        None => existing.summary.fields,
    };
    let fields_json = serde_json::to_string(&fields)?;
    let sort_order = payload.sort_order.unwrap_or(existing.summary.sort_order);

    conn.execute(
        "UPDATE custom_boards SET
            name = ?2,
            description = ?3,
            icon = ?4,
            color = ?5,
            default_view = ?6,
            fields_json = ?7,
            sort_order = ?8,
            updated_at = ?9
         WHERE id = ?1",
        params![
            board_id,
            name,
            description,
            icon,
            color,
            board_view_mode_to_str(default_view),
            fields_json,
            i64::from(sort_order),
            now_rfc3339(),
        ],
    )?;

    get_board(conn, state, &board_id)
}

/// Deletes a custom board (foreign keys cascade to items, maps, nodes, and edges).
pub fn delete_board(conn: &Connection, id: &str) -> AppResult<()> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("面板 ID 不能为空。"));
    }
    let affected = conn.execute("DELETE FROM custom_boards WHERE id = ?1", params![trimmed])?;
    if affected == 0 {
        return Err(AppError::not_found("未找到指定的自定义面板，可能已被删除。"));
    }
    Ok(())
}

// --- Board Items CRUD ---

/// Lists items of a custom board with keyword, primary status, tag, pinned/favorite filtering,
/// sorting, pagination, and full primary-status distribution counts.
pub fn list_board_items(
    conn: &Connection,
    state: &AppState,
    query: &ListBoardItemsQuery,
) -> AppResult<BoardItemListResult> {
    let board = get_board(conn, state, &query.board_id)?;
    let primary_status_field_id = board
        .summary
        .fields
        .iter()
        .find(|f| f.is_primary_status)
        .map(|f| f.id.clone());

    let order_clause = match query.sort.unwrap_or_default() {
        BoardItemSortBy::PinnedUpdatedDesc => {
            " ORDER BY pinned DESC, updated_at DESC, created_at DESC"
        }
        BoardItemSortBy::UpdatedDesc => " ORDER BY updated_at DESC, created_at DESC",
        BoardItemSortBy::CreatedDesc => " ORDER BY created_at DESC",
        BoardItemSortBy::SortOrderAsc => " ORDER BY sort_order ASC, updated_at DESC",
        BoardItemSortBy::TitleAsc => " ORDER BY title COLLATE NOCASE ASC, updated_at DESC",
    };

    let sql = format!(
        "SELECT
            id, board_id, title, subtitle, summary, cover_media_path,
            field_values_json, tags_json, linked_knowledge_ids_json,
            pinned, favorite, sort_order, created_at, updated_at
         FROM custom_board_items
         WHERE board_id = ?1{order_clause}"
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![board.summary.id], |row| {
        map_board_item_row(state, row)
    })?;

    let mut all_items = Vec::new();
    for item in rows {
        all_items.push(item?);
    }

    // Compute primary-status counts across ALL items in the board
    let mut status_counts: HashMap<String, u32> = HashMap::new();
    if let Some(ref field_id) = primary_status_field_id {
        for item in &all_items {
            let val = item
                .field_values
                .get(field_id)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("__unset__");
            *status_counts.entry(val.to_string()).or_insert(0) += 1;
        }
    }

    let keyword_lower = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let status_filter = query
        .status_value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"));
    let tag_filter = query
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"));

    let mut filtered: Vec<BoardItem> = all_items
        .into_iter()
        .filter(|item| {
            if let Some(p) = query.pinned {
                if item.pinned != p {
                    return false;
                }
            }
            if let Some(f) = query.favorite {
                if item.favorite != f {
                    return false;
                }
            }
            if let Some(desired_status) = status_filter {
                let Some(ref field_id) = primary_status_field_id else {
                    return false;
                };
                let actual = item
                    .field_values
                    .get(field_id)
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .unwrap_or("__unset__");
                if actual != desired_status {
                    return false;
                }
            }
            if let Some(desired_tag) = tag_filter {
                let has_tag = item
                    .tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(desired_tag));
                let has_multiselect = item.field_values.values().any(|v| {
                    v.as_array().is_some_and(|arr| {
                        arr.iter()
                            .filter_map(serde_json::Value::as_str)
                            .any(|s| s.eq_ignore_ascii_case(desired_tag))
                    })
                });
                if !has_tag && !has_multiselect {
                    return false;
                }
            }
            if let Some(ref kw) = keyword_lower {
                let matches_meta = item.title.to_lowercase().contains(kw)
                    || item.subtitle.to_lowercase().contains(kw)
                    || item.summary.to_lowercase().contains(kw)
                    || item.tags.iter().any(|t| t.to_lowercase().contains(kw));
                let matches_fields = item.field_values.values().any(|v| match v {
                    serde_json::Value::String(s) => s.to_lowercase().contains(kw),
                    serde_json::Value::Array(arr) => arr
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .any(|s| s.to_lowercase().contains(kw)),
                    _ => false,
                });
                if !matches_meta && !matches_fields {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = u32::try_from(filtered.len()).unwrap_or(0);
    let offset = usize::try_from(query.offset.unwrap_or(0)).unwrap_or(0);
    let limit = usize::try_from(
        query
            .limit
            .unwrap_or(DEFAULT_BOARD_ITEMS_LIMIT)
            .clamp(1, MAX_BOARD_ITEMS_LIMIT),
    )
    .unwrap_or(DEFAULT_BOARD_ITEMS_LIMIT as usize);

    let items = if offset >= filtered.len() {
        Vec::new()
    } else {
        filtered.drain(offset..).take(limit).collect()
    };

    Ok(BoardItemListResult {
        items,
        total,
        status_counts,
    })
}

/// Loads a single `BoardItem` by ID.
pub fn get_board_item(conn: &Connection, state: &AppState, id: &str) -> AppResult<BoardItem> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("条目 ID 不能为空。"));
    }

    let found = conn
        .query_row(
            "SELECT
                id, board_id, title, subtitle, summary, cover_media_path,
                field_values_json, tags_json, linked_knowledge_ids_json,
                pinned, favorite, sort_order, created_at, updated_at
             FROM custom_board_items
             WHERE id = ?1",
            params![trimmed],
            |row| map_board_item_row(state, row),
        )
        .optional()?;

    found.ok_or_else(|| AppError::not_found("未找到指定的面板条目。"))
}

/// Creates a new item in an existing custom board.
pub fn create_board_item(
    conn: &Connection,
    state: &AppState,
    payload: &CreateBoardItemPayload,
) -> AppResult<BoardItem> {
    let board = get_board(conn, state, &payload.board_id)?;
    let title = payload.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::validation("条目标题不能为空且不能超过 200 个字符。"));
    }

    let subtitle = payload.subtitle.as_deref().unwrap_or("").trim().to_string();
    let summary = payload.summary.as_deref().unwrap_or("").trim().to_string();
    let cover_media_path =
        validate_optional_cover_path(state, payload.cover_media_path.as_deref())?;
    let field_values = match payload.field_values.as_ref() {
        Some(map) => sanitize_field_values_map(&board.summary.fields, map)?,
        None => HashMap::new(),
    };
    let field_values_json = serde_json::to_string(&field_values)?;
    let tags = sanitize_tags(payload.tags.as_deref().unwrap_or(&[]));
    let tags_json = serde_json::to_string(&tags)?;

    let linked_ids: Vec<String> = payload
        .linked_knowledge_ids
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let linked_json = serde_json::to_string(&linked_ids)?;

    let sort_order = match payload.sort_order {
        Some(val) => i64::from(val),
        None => {
            let max_sort: i64 = conn.query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM custom_board_items WHERE board_id = ?1",
                params![board.summary.id],
                |row| row.get(0),
            )?;
            max_sort + 10
        }
    };

    let id = new_id("bitem");
    let now = now_rfc3339();
    conn.execute(
        "INSERT INTO custom_board_items (
            id, board_id, title, subtitle, summary, cover_media_path,
            field_values_json, tags_json, linked_knowledge_ids_json,
            pinned, favorite, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            board.summary.id,
            title,
            subtitle,
            summary,
            cover_media_path,
            field_values_json,
            tags_json,
            linked_json,
            i64::from(payload.pinned.unwrap_or(false)),
            i64::from(payload.favorite.unwrap_or(false)),
            sort_order,
            now,
            now,
        ],
    )?;
    touch_board_updated_at(conn, &board.summary.id)?;

    get_board_item(conn, state, &id)
}

/// Updates an existing board item's metadata, cover, tags, linked knowledge IDs, or field values.
pub fn update_board_item(
    conn: &Connection,
    state: &AppState,
    id: &str,
    payload: &UpdateBoardItemPayload,
) -> AppResult<BoardItem> {
    let existing = get_board_item(conn, state, id)?;
    let board = get_board(conn, state, &existing.board_id)?;

    let title = match payload.title.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 200 {
                return Err(AppError::validation("条目标题不能为空且不能超过 200 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.title,
    };
    let subtitle = payload
        .subtitle
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.subtitle);
    let summary = payload
        .summary
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.summary);
    let cover_media_path = match &payload.cover_media_path {
        Some(Some(rel)) => validate_optional_cover_path(state, Some(rel.as_str()))?,
        Some(None) => None,
        None => existing.cover_media_path,
    };
    let field_values = match payload.field_values.as_ref() {
        Some(map) => sanitize_field_values_map(&board.summary.fields, map)?,
        None => existing.field_values,
    };
    let field_values_json = serde_json::to_string(&field_values)?;
    let tags = match payload.tags.as_deref() {
        Some(list) => sanitize_tags(list),
        None => existing.tags,
    };
    let tags_json = serde_json::to_string(&tags)?;
    let linked_ids = match payload.linked_knowledge_ids.as_deref() {
        Some(list) => list
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        None => existing.linked_knowledge_ids,
    };
    let linked_json = serde_json::to_string(&linked_ids)?;
    let pinned = payload.pinned.unwrap_or(existing.pinned);
    let favorite = payload.favorite.unwrap_or(existing.favorite);
    let sort_order = payload.sort_order.unwrap_or(existing.sort_order);

    conn.execute(
        "UPDATE custom_board_items SET
            title = ?2,
            subtitle = ?3,
            summary = ?4,
            cover_media_path = ?5,
            field_values_json = ?6,
            tags_json = ?7,
            linked_knowledge_ids_json = ?8,
            pinned = ?9,
            favorite = ?10,
            sort_order = ?11,
            updated_at = ?12
         WHERE id = ?1",
        params![
            existing.id,
            title,
            subtitle,
            summary,
            cover_media_path,
            field_values_json,
            tags_json,
            linked_json,
            i64::from(pinned),
            i64::from(favorite),
            i64::from(sort_order),
            now_rfc3339(),
        ],
    )?;
    touch_board_updated_at(conn, &existing.board_id)?;

    get_board_item(conn, state, &existing.id)
}

/// Deletes a board item (foreign key cascades to any map nodes referencing it).
/// Returns the parent `board_id` so commands can broadcast `EVENT_BOARD_CHANGED`.
pub fn delete_board_item(conn: &Connection, id: &str) -> AppResult<String> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("条目 ID 不能为空。"));
    }

    let board_id_opt: Option<String> = conn
        .query_row(
            "SELECT board_id FROM custom_board_items WHERE id = ?1",
            params![trimmed],
            |row| row.get(0),
        )
        .optional()?;

    let Some(board_id) = board_id_opt else {
        return Err(AppError::not_found("未找到指定的面板条目，可能已被删除。"));
    };

    conn.execute("DELETE FROM custom_board_items WHERE id = ?1", params![trimmed])?;
    touch_board_updated_at(conn, &board_id)?;
    Ok(board_id)
}

/// Atomically patches a single field on a board item:
/// - Supports `counterDelta` (`+1` / `-1` etc.) clamped to `>= 0` and optional `counterMax`;
/// - Strictly validates `url` fields (`http://` / `https://` only) and `rating` bounds.
pub fn patch_board_item_field(
    conn: &Connection,
    state: &AppState,
    payload: &PatchBoardItemFieldPayload,
) -> AppResult<BoardItem> {
    let existing = get_board_item(conn, state, &payload.item_id)?;
    let board = get_board(conn, state, &existing.board_id)?;

    let field_id = payload.field_id.trim();
    let Some(def) = board.summary.fields.iter().find(|f| f.id == field_id) else {
        return Err(AppError::not_found("未找到对应的自定义字段定义。"));
    };

    let mut values = existing.field_values.clone();
    if let Some(delta) = payload.counter_delta {
        if def.field_type != BoardFieldType::Counter {
            return Err(AppError::validation(format!(
                "字段「{}」不是计数器类型，不支持增量调整。",
                def.name
            )));
        }
        let current = values
            .get(field_id)
            .and_then(|v| parse_non_negative_i64(v).ok())
            .unwrap_or(0);
        let next = clamp_counter(current.saturating_add(i64::from(delta)), def.counter_max);
        values.insert(field_id.to_string(), serde_json::Value::Number(next.into()));
    } else {
        match payload.value.as_ref() {
            None | Some(serde_json::Value::Null) => {
                values.remove(field_id);
            }
            Some(raw_val) => match sanitize_single_field_value(def, raw_val)? {
                Some(norm) => {
                    values.insert(field_id.to_string(), norm);
                }
                None => {
                    values.remove(field_id);
                }
            },
        }
    }

    let values_json = serde_json::to_string(&values)?;
    conn.execute(
        "UPDATE custom_board_items SET field_values_json = ?2, updated_at = ?3 WHERE id = ?1",
        params![existing.id, values_json, now_rfc3339()],
    )?;
    touch_board_updated_at(conn, &existing.board_id)?;

    get_board_item(conn, state, &existing.id)
}

/// Links or unlinks a knowledge item ID to/from a board item (validates knowledge item exists when linking).
pub fn link_board_item_knowledge(
    conn: &Connection,
    state: &AppState,
    payload: &LinkBoardItemKnowledgePayload,
) -> AppResult<BoardItem> {
    let existing = get_board_item(conn, state, &payload.item_id)?;
    let ki_id = payload.knowledge_item_id.trim();
    if ki_id.is_empty() {
        return Err(AppError::validation("知识库条目 ID 不能为空。"));
    }

    let mut linked = existing.linked_knowledge_ids.clone();
    if payload.link {
        let ki_exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM knowledge_items WHERE id = ?1",
            params![ki_id],
            |row| row.get(0),
        )?;
        if ki_exists == 0 {
            return Err(AppError::not_found("未找到指定的知识库条目，无法建立关联。"));
        }
        if !linked.iter().any(|existing_id| existing_id == ki_id) {
            linked.push(ki_id.to_string());
        }
    } else {
        linked.retain(|existing_id| existing_id != ki_id);
    }

    let linked_json = serde_json::to_string(&linked)?;
    conn.execute(
        "UPDATE custom_board_items SET linked_knowledge_ids_json = ?2, updated_at = ?3 WHERE id = ?1",
        params![existing.id, linked_json, now_rfc3339()],
    )?;
    touch_board_updated_at(conn, &existing.board_id)?;

    get_board_item(conn, state, &existing.id)
}

/// Removes deleted knowledge item IDs from `custom_board_items.linked_knowledge_ids_json`
/// without deleting the referencing board items.
pub(crate) fn unlink_deleted_knowledge_ids(
    conn: &Connection,
    deleted_ids: &[String],
) -> AppResult<()> {
    if deleted_ids.is_empty() {
        return Ok(());
    }

    let table_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'custom_board_items'",
        [],
        |row| row.get(0),
    )?;
    if table_exists == 0 {
        return Ok(());
    }

    let deleted_set: HashSet<&str> = deleted_ids.iter().map(String::as_str).collect();
    let mut stmt = conn.prepare(
        "SELECT id, board_id, linked_knowledge_ids_json
         FROM custom_board_items
         WHERE linked_knowledge_ids_json != '[]'",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;

    let mut updates: Vec<(String, String, String)> = Vec::new();
    for row in rows {
        let (item_id, board_id, raw_json) = row?;
        let mut linked = parse_string_vec_json(&raw_json);
        let before_len = linked.len();
        linked.retain(|id| !deleted_set.contains(id.as_str()));
        if linked.len() != before_len {
            let new_json = serde_json::to_string(&linked)?;
            updates.push((item_id, board_id, new_json));
        }
    }

    if !updates.is_empty() {
        let now = now_rfc3339();
        let mut touched_boards: HashSet<String> = HashSet::new();
        for (item_id, board_id, new_json) in updates {
            conn.execute(
                "UPDATE custom_board_items
                 SET linked_knowledge_ids_json = ?2, updated_at = ?3
                 WHERE id = ?1",
                params![item_id, new_json, now],
            )?;
            touched_boards.insert(board_id);
        }
        for board_id in touched_boards {
            touch_board_updated_at(conn, &board_id)?;
        }
    }

    Ok(())
}

// --- Multi-Maps & Canvas CRUD ---

/// Lists all series flow maps under a custom board.
pub fn list_board_maps(conn: &Connection, board_id: &str) -> AppResult<Vec<BoardMapSummary>> {
    let trimmed = board_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("面板 ID 不能为空。"));
    }

    let mut stmt = conn.prepare(
        "SELECT
            m.id,
            m.board_id,
            m.name,
            m.description,
            m.direction,
            m.viewport_json,
            m.sort_order,
            (SELECT COUNT(*) FROM custom_board_map_nodes n WHERE n.map_id = m.id) AS node_count,
            (SELECT COUNT(*) FROM custom_board_map_edges e WHERE e.map_id = m.id) AS edge_count,
            m.created_at,
            m.updated_at
         FROM custom_board_maps m
         WHERE m.board_id = ?1
         ORDER BY m.sort_order ASC, m.created_at ASC",
    )?;
    let rows = stmt.query_map(params![trimmed], map_board_map_summary_row)?;
    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

fn get_map_summary(conn: &Connection, map_id: &str) -> AppResult<BoardMapSummary> {
    let trimmed = map_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("导图 ID 不能为空。"));
    }

    let found = conn
        .query_row(
            "SELECT
                m.id,
                m.board_id,
                m.name,
                m.description,
                m.direction,
                m.viewport_json,
                m.sort_order,
                (SELECT COUNT(*) FROM custom_board_map_nodes n WHERE n.map_id = m.id) AS node_count,
                (SELECT COUNT(*) FROM custom_board_map_edges e WHERE e.map_id = m.id) AS edge_count,
                m.created_at,
                m.updated_at
             FROM custom_board_maps m
             WHERE m.id = ?1",
            params![trimmed],
            map_board_map_summary_row,
        )
        .optional()?;

    found.ok_or_else(|| AppError::not_found("未找到指定的系列导图。"))
}

/// Loads full `BoardMapDetail` (`map`, `nodes`, `edges`, and hydrated `items_by_id`).
pub fn get_board_map(
    conn: &Connection,
    state: &AppState,
    map_id: &str,
) -> AppResult<BoardMapDetail> {
    let map = get_map_summary(conn, map_id)?;

    let mut node_stmt = conn.prepare(
        "SELECT
            id, map_id, node_type, item_id, parent_group_id, label, note_text,
            color, x, y, width, z_index, height, created_at, updated_at
         FROM custom_board_map_nodes
         WHERE map_id = ?1
         ORDER BY z_index ASC, created_at ASC",
    )?;
    let node_rows = node_stmt.query_map(params![map.id], map_board_map_node_row)?;
    let mut nodes = Vec::new();
    for item in node_rows {
        nodes.push(item?);
    }

    let mut edge_stmt = conn.prepare(
        "SELECT
            id, map_id, source_node_id, target_node_id, edge_type, label,
            animated, created_at, updated_at
         FROM custom_board_map_edges
         WHERE map_id = ?1
         ORDER BY created_at ASC",
    )?;
    let edge_rows = edge_stmt.query_map(params![map.id], map_board_map_edge_row)?;
    let mut edges = Vec::new();
    for item in edge_rows {
        edges.push(item?);
    }

    let mut items_by_id = HashMap::new();
    for node in &nodes {
        if let Some(ref item_id) = node.item_id {
            if !items_by_id.contains_key(item_id) {
                if let Ok(item) = get_board_item(conn, state, item_id) {
                    items_by_id.insert(item_id.clone(), item);
                }
            }
        }
    }

    Ok(BoardMapDetail {
        map,
        nodes,
        edges,
        items_by_id,
    })
}

/// Creates a new map under an existing custom board.
pub fn create_board_map(
    conn: &Connection,
    state: &AppState,
    payload: &CreateBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    let board = get_board(conn, state, &payload.board_id)?;
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(AppError::validation("导图名称不能为空且不能超过 100 个字符。"));
    }

    let description = payload.description.as_deref().unwrap_or("").trim().to_string();
    let direction = payload.direction.unwrap_or(BoardMapDirection::Lr);
    let max_sort: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), 0) FROM custom_board_maps WHERE board_id = ?1",
        params![board.summary.id],
        |row| row.get(0),
    )?;

    let id = new_id("bmap");
    let now = now_rfc3339();
    conn.execute(
        "INSERT INTO custom_board_maps (
            id, board_id, name, description, direction, viewport_json, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8)",
        params![
            id,
            board.summary.id,
            name,
            description,
            board_map_direction_to_str(direction),
            max_sort + 10,
            now,
            now,
        ],
    )?;
    touch_board_updated_at(conn, &board.summary.id)?;

    get_board_map(conn, state, &id)
}

/// Updates an existing board map's metadata, direction, viewport, or sort order.
pub fn update_board_map(
    conn: &Connection,
    state: &AppState,
    map_id: &str,
    payload: &UpdateBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    let existing = get_map_summary(conn, map_id)?;

    let name = match payload.name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 100 {
                return Err(AppError::validation("导图名称不能为空且不能超过 100 个字符。"));
            }
            trimmed.to_string()
        }
        None => existing.name,
    };
    let description = payload
        .description
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.description);
    let direction = payload.direction.unwrap_or(existing.direction);
    let viewport = match &payload.viewport {
        Some(Some(vp)) => {
            validate_viewport(vp)?;
            Some(vp.clone())
        }
        Some(None) => None,
        None => existing.viewport,
    };
    let viewport_json = viewport.as_ref().map(serde_json::to_string).transpose()?;
    let sort_order = payload.sort_order.unwrap_or(existing.sort_order);

    conn.execute(
        "UPDATE custom_board_maps SET
            name = ?2,
            description = ?3,
            direction = ?4,
            viewport_json = ?5,
            sort_order = ?6,
            updated_at = ?7
         WHERE id = ?1",
        params![
            existing.id,
            name,
            description,
            board_map_direction_to_str(direction),
            viewport_json,
            i64::from(sort_order),
            now_rfc3339(),
        ],
    )?;
    touch_board_updated_at(conn, &existing.board_id)?;

    get_board_map(conn, state, &existing.id)
}

/// Deletes a board map (cascades nodes & edges, never deletes board items).
/// Returns the parent `board_id`.
pub fn delete_board_map(conn: &Connection, map_id: &str) -> AppResult<String> {
    let existing = get_map_summary(conn, map_id)?;
    conn.execute("DELETE FROM custom_board_maps WHERE id = ?1", params![existing.id])?;
    touch_board_updated_at(conn, &existing.board_id)?;
    Ok(existing.board_id)
}

fn validate_parent_group(
    conn: &Connection,
    map_id: &str,
    node_id: Option<&str>,
    parent_group_id: &str,
) -> AppResult<()> {
    let trimmed = parent_group_id.trim();
    if let Some(self_id) = node_id {
        if self_id == trimmed {
            return Err(AppError::validation("节点不能将自身设为父分组。"));
        }
    }
    let parent_meta: Option<(String, String)> = conn
        .query_row(
            "SELECT map_id, node_type FROM custom_board_map_nodes WHERE id = ?1",
            params![trimmed],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((parent_map_id, parent_type)) = parent_meta else {
        return Err(AppError::not_found("指定的父分组节点不存在。"));
    };
    if parent_map_id != map_id {
        return Err(AppError::validation("父分组节点必须位于同一张导图内。"));
    }
    if !parent_type.eq_ignore_ascii_case("group") {
        return Err(AppError::validation("父节点必须是分组框（group）类型。"));
    }
    Ok(())
}

fn get_map_node_by_id(conn: &Connection, node_id: &str) -> AppResult<BoardMapNode> {
    let found = conn
        .query_row(
            "SELECT
                id, map_id, node_type, item_id, parent_group_id, label, note_text,
                color, x, y, width, z_index, height, created_at, updated_at
             FROM custom_board_map_nodes
             WHERE id = ?1",
            params![node_id.trim()],
            map_board_map_node_row,
        )
        .optional()?;
    found.ok_or_else(|| AppError::not_found("未找到指定的导图节点。"))
}

/// Creates or updates a node (`item`, `group`, or `note`) on a board map.
pub fn upsert_board_map_node(
    conn: &Connection,
    payload: &UpsertBoardMapNodePayload,
) -> AppResult<(BoardMapNode, String)> {
    let map = get_map_summary(conn, &payload.map_id)?;
    let x = validate_finite(payload.x, "节点 X 坐标")?;
    let y = validate_finite(payload.y, "节点 Y 坐标")?;
    let width = payload
        .width
        .map(|w| validate_finite(w, "节点宽度"))
        .transpose()?;
    let height = payload
        .height
        .map(|h| validate_finite(h, "节点高度"))
        .transpose()?;

    let validated_item_id = match payload.node_type {
        BoardMapNodeType::Item => {
            let item_id = payload
                .item_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AppError::validation("条目类型节点必须关联 itemId。"))?;
            let item_board_id: Option<String> = conn
                .query_row(
                    "SELECT board_id FROM custom_board_items WHERE id = ?1",
                    params![item_id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(item_board) = item_board_id else {
                return Err(AppError::not_found("节点引用的面板条目不存在。"));
            };
            if item_board != map.board_id {
                return Err(AppError::validation("导图节点引用的条目必须属于当前面板。"));
            }
            Some(item_id.to_string())
        }
        BoardMapNodeType::Group | BoardMapNodeType::Note => None,
    };

    let existing_opt = payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|id| get_map_node_by_id(conn, id))
        .transpose()?;

    if let Some(ref existing) = existing_opt {
        if existing.map_id != map.id {
            return Err(AppError::validation("节点不属于指定的导图。"));
        }
    }

    let self_id_ref = existing_opt.as_ref().map(|n| n.id.as_str());
    let parent_group_id = match &payload.parent_group_id {
        Some(Some(gid)) if !gid.trim().is_empty() => {
            if payload.node_type == BoardMapNodeType::Group {
                return Err(AppError::validation("分组框节点不支持再嵌套父分组。"));
            }
            validate_parent_group(conn, &map.id, self_id_ref, gid)?;
            Some(gid.trim().to_string())
        }
        Some(_) => None,
        None => existing_opt.as_ref().and_then(|n| n.parent_group_id.clone()),
    };

    let color = match &payload.color {
        Some(Some(c)) if !c.trim().is_empty() => Some(c.trim().chars().take(24).collect()),
        Some(_) => None,
        None => existing_opt.as_ref().and_then(|n| n.color.clone()),
    };

    let label = payload
        .label
        .as_deref()
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| {
            existing_opt
                .as_ref()
                .map(|n| n.label.clone())
                .unwrap_or_default()
        });
    let note_text = payload.note_text.clone().unwrap_or_else(|| {
        existing_opt
            .as_ref()
            .map(|n| n.note_text.clone())
            .unwrap_or_default()
    });
    let default_z = if payload.node_type == BoardMapNodeType::Group {
        0
    } else {
        10
    };
    let z_index = payload
        .z_index
        .unwrap_or_else(|| existing_opt.as_ref().map_or(default_z, |n| n.z_index));

    let now = now_rfc3339();
    let target_id = if let Some(existing) = existing_opt {
        conn.execute(
            "UPDATE custom_board_map_nodes SET
                node_type = ?2,
                item_id = ?3,
                parent_group_id = ?4,
                label = ?5,
                note_text = ?6,
                color = ?7,
                x = ?8,
                y = ?9,
                width = ?10,
                height = ?11,
                z_index = ?12,
                updated_at = ?13
             WHERE id = ?1",
            params![
                existing.id,
                board_map_node_type_to_str(payload.node_type),
                validated_item_id,
                parent_group_id,
                label,
                note_text,
                color,
                x,
                y,
                width.or(existing.width),
                height.or(existing.height),
                i64::from(z_index),
                now,
            ],
        )?;
        existing.id
    } else {
        let generated_id = payload
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| new_id("bnode"));
        conn.execute(
            "INSERT INTO custom_board_map_nodes (
                id, map_id, node_type, item_id, parent_group_id, label, note_text,
                color, x, y, width, height, z_index, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                generated_id,
                map.id,
                board_map_node_type_to_str(payload.node_type),
                validated_item_id,
                parent_group_id,
                label,
                note_text,
                color,
                x,
                y,
                width,
                height,
                i64::from(z_index),
                now,
                now,
            ],
        )?;
        generated_id
    };

    touch_map_updated_at(conn, &map.id)?;
    let node = get_map_node_by_id(conn, &target_id)?;
    Ok((node, map.board_id))
}

/// Deletes a board map node (cascades edges; children of a deleted group get `parent_group_id = NULL`).
/// Returns `(board_id, map_id)`.
pub fn delete_board_map_node(conn: &Connection, node_id: &str) -> AppResult<(String, String)> {
    let node = get_map_node_by_id(conn, node_id)?;
    let map = get_map_summary(conn, &node.map_id)?;
    conn.execute(
        "DELETE FROM custom_board_map_nodes WHERE id = ?1",
        params![node.id],
    )?;
    touch_map_updated_at(conn, &map.id)?;
    Ok((map.board_id, map.id))
}

/// Transactionally persists a batch of node coordinates/dimensions/group memberships and optional viewport.
pub fn batch_update_board_map_layout(
    conn: &Connection,
    state: &AppState,
    payload: &BatchUpdateBoardMapLayoutPayload,
) -> AppResult<BoardMapDetail> {
    let map = get_map_summary(conn, &payload.map_id)?;
    if let Some(ref vp) = payload.viewport {
        validate_viewport(vp)?;
    }

    let now = now_rfc3339();
    conn.execute_batch("SAVEPOINT origicue_batch_map_layout;")?;
    let tx_res = (|| -> AppResult<()> {
        for patch in &payload.nodes {
            let x = validate_finite(patch.x, "节点 X 坐标")?;
            let y = validate_finite(patch.y, "节点 Y 坐标")?;
            let width = patch
                .width
                .map(|w| validate_finite(w, "节点宽度"))
                .transpose()?;
            let height = patch
                .height
                .map(|h| validate_finite(h, "节点高度"))
                .transpose()?;

            let node = get_map_node_by_id(conn, &patch.node_id)?;
            if node.map_id != map.id {
                return Err(AppError::validation("批量更新的节点不属于目标导图。"));
            }

            let next_parent = match &patch.parent_group_id {
                Some(Some(gid)) if !gid.trim().is_empty() => {
                    if node.node_type == BoardMapNodeType::Group {
                        return Err(AppError::validation("分组框节点不能归属到其他分组内。"));
                    }
                    validate_parent_group(conn, &map.id, Some(&node.id), gid)?;
                    Some(gid.trim().to_string())
                }
                Some(_) => None,
                None => node.parent_group_id,
            };

            let next_width = width.or(node.width);
            let next_height = height.or(node.height);
            let next_z = patch.z_index.unwrap_or(node.z_index);

            conn.execute(
                "UPDATE custom_board_map_nodes SET
                    x = ?2,
                    y = ?3,
                    width = ?4,
                    height = ?5,
                    parent_group_id = ?6,
                    z_index = ?7,
                    updated_at = ?8
                 WHERE id = ?1",
                params![
                    node.id,
                    x,
                    y,
                    next_width,
                    next_height,
                    next_parent,
                    i64::from(next_z),
                    now,
                ],
            )?;
        }

        if let Some(ref vp) = payload.viewport {
            let vp_json = serde_json::to_string(vp)?;
            conn.execute(
                "UPDATE custom_board_maps SET viewport_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![map.id, vp_json, now],
            )?;
        } else {
            conn.execute(
                "UPDATE custom_board_maps SET updated_at = ?2 WHERE id = ?1",
                params![map.id, now],
            )?;
        }

        touch_board_updated_at(conn, &map.board_id)?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_batch_map_layout;")?;
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_batch_map_layout; RELEASE SAVEPOINT origicue_batch_map_layout;",
            );
            return Err(err);
        }
    }

    get_board_map(conn, state, &map.id)
}

fn get_map_edge_by_id(conn: &Connection, edge_id: &str) -> AppResult<BoardMapEdge> {
    let found = conn
        .query_row(
            "SELECT
                id, map_id, source_node_id, target_node_id, edge_type, label,
                animated, created_at, updated_at
             FROM custom_board_map_edges
             WHERE id = ?1",
            params![edge_id.trim()],
            map_board_map_edge_row,
        )
        .optional()?;
    found.ok_or_else(|| AppError::not_found("未找到指定的导图连线。"))
}

/// Creates or updates a directed edge between two distinct nodes on the same map.
pub fn upsert_board_map_edge(
    conn: &Connection,
    payload: &UpsertBoardMapEdgePayload,
) -> AppResult<(BoardMapEdge, String)> {
    let map = get_map_summary(conn, &payload.map_id)?;
    let src = payload.source_node_id.trim();
    let dst = payload.target_node_id.trim();
    if src.is_empty() || dst.is_empty() {
        return Err(AppError::validation("连线的起点和终点节点 ID 均不能为空。"));
    }
    if src == dst {
        return Err(AppError::validation("连线的起点与终点不能为同一个节点。"));
    }

    let src_node = get_map_node_by_id(conn, src)?;
    let dst_node = get_map_node_by_id(conn, dst)?;
    if src_node.map_id != map.id || dst_node.map_id != map.id {
        return Err(AppError::validation("连线的两端节点必须属于同一张导图。"));
    }

    let label = payload.label.as_deref().unwrap_or("").trim().to_string();
    let animated = payload.animated.unwrap_or(false);
    let now = now_rfc3339();

    let existing_opt = payload
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|id| get_map_edge_by_id(conn, id))
        .transpose()?;

    let target_id = if let Some(existing) = existing_opt {
        if existing.map_id != map.id {
            return Err(AppError::validation("连线不属于指定的导图。"));
        }
        conn.execute(
            "UPDATE custom_board_map_edges SET
                source_node_id = ?2,
                target_node_id = ?3,
                edge_type = ?4,
                label = ?5,
                animated = ?6,
                updated_at = ?7
             WHERE id = ?1",
            params![
                existing.id,
                src,
                dst,
                board_map_edge_type_to_str(payload.edge_type),
                label,
                i64::from(animated),
                now,
            ],
        )?;
        existing.id
    } else {
        let generated_id = new_id("bedge");
        conn.execute(
            "INSERT INTO custom_board_map_edges (
                id, map_id, source_node_id, target_node_id, edge_type, label,
                animated, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                generated_id,
                map.id,
                src,
                dst,
                board_map_edge_type_to_str(payload.edge_type),
                label,
                i64::from(animated),
                now,
                now,
            ],
        )?;
        generated_id
    };

    touch_map_updated_at(conn, &map.id)?;
    let edge = get_map_edge_by_id(conn, &target_id)?;
    Ok((edge, map.board_id))
}

/// Deletes a board map edge. Returns `(board_id, map_id)`.
pub fn delete_board_map_edge(conn: &Connection, edge_id: &str) -> AppResult<(String, String)> {
    let edge = get_map_edge_by_id(conn, edge_id)?;
    let map = get_map_summary(conn, &edge.map_id)?;
    conn.execute(
        "DELETE FROM custom_board_map_edges WHERE id = ?1",
        params![edge.id],
    )?;
    touch_map_updated_at(conn, &map.id)?;
    Ok((map.board_id, map.id))
}

// --- Transactional AI Generated Map Application (exported for `rust-providers`) ---

/// Applies a previewed `GeneratedBoardMapDraft` inside a single SQLite savepoint transaction:
/// 1. Creates (or replaces/updates) the target map;
/// 2. Creates `group` nodes;
/// 3. Reuses existing items by ID or exact case-insensitive trimmed title, or inserts missing items;
/// 4. Creates `item` and `note` nodes with clean initial layout coordinates;
/// 5. Creates deduplicated directed edges (skipping dangling or self-loop temp IDs).
pub fn apply_generated_board_map(
    conn: &Connection,
    state: &AppState,
    payload: &ApplyGeneratedBoardMapPayload,
) -> AppResult<BoardMapDetail> {
    let board = get_board(conn, state, &payload.board_id)?;
    let draft = &payload.draft;
    let map_name = {
        let trimmed = draft.name.trim();
        if trimmed.is_empty() {
            "系列关系导图".to_string()
        } else {
            trimmed.chars().take(100).collect()
        }
    };
    let map_desc = draft.description.trim().to_string();
    let now = now_rfc3339();

    conn.execute_batch("SAVEPOINT origicue_apply_gen_map;")?;
    let tx_res = (|| -> AppResult<String> {
        let map_id = if let Some(target_id) = payload
            .target_map_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let existing_map = get_map_summary(conn, target_id)?;
            if existing_map.board_id != board.summary.id {
                return Err(AppError::validation("目标导图不属于当前面板。"));
            }
            if payload.replace_existing.unwrap_or(false) {
                conn.execute(
                    "DELETE FROM custom_board_map_edges WHERE map_id = ?1",
                    params![existing_map.id],
                )?;
                conn.execute(
                    "DELETE FROM custom_board_map_nodes WHERE map_id = ?1",
                    params![existing_map.id],
                )?;
            }
            conn.execute(
                "UPDATE custom_board_maps SET
                    name = ?2,
                    description = ?3,
                    direction = ?4,
                    updated_at = ?5
                 WHERE id = ?1",
                params![
                    existing_map.id,
                    map_name,
                    map_desc,
                    board_map_direction_to_str(draft.direction),
                    now,
                ],
            )?;
            existing_map.id
        } else {
            let max_sort: i64 = conn.query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM custom_board_maps WHERE board_id = ?1",
                params![board.summary.id],
                |row| row.get(0),
            )?;
            let generated_map_id = new_id("bmap");
            conn.execute(
                "INSERT INTO custom_board_maps (
                    id, board_id, name, description, direction, viewport_json, sort_order, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8)",
                params![
                    generated_map_id,
                    board.summary.id,
                    map_name,
                    map_desc,
                    board_map_direction_to_str(draft.direction),
                    max_sort + 10,
                    now,
                    now,
                ],
            )?;
            generated_map_id
        };

        // Load existing items of this board for exact title deduplication
        let mut existing_item_ids: HashSet<String> = HashSet::new();
        let mut title_to_item_id: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, title FROM custom_board_items WHERE board_id = ?1",
            )?;
            let rows = stmt.query_map(params![board.summary.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for pair in rows {
                let (iid, title) = pair?;
                let key = title.trim().to_lowercase();
                existing_item_ids.insert(iid.clone());
                title_to_item_id.entry(key).or_insert(iid);
            }
        }

        let mut temp_to_node_id: HashMap<String, String> = HashMap::new();
        let mut group_temp_to_node_id: HashMap<String, String> = HashMap::new();
        let mut group_child_counts: HashMap<String, usize> = HashMap::new();
        let is_lr = draft.direction == BoardMapDirection::Lr;

        // 1. Insert group nodes
        for (idx, grp) in draft.groups.iter().enumerate() {
            let group_node_id = new_id("bnode");
            let label = {
                let t = grp.label.trim();
                if t.is_empty() {
                    format!("阶段 {}", idx + 1)
                } else {
                    t.to_string()
                }
            };
            let color = grp
                .color
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);
            let (gx, gy, gw, gh) = if is_lr {
                (40.0 + (idx as f64) * 380.0, 40.0, 330.0, 460.0)
            } else {
                (40.0, 40.0 + (idx as f64) * 280.0, 660.0, 230.0)
            };

            conn.execute(
                "INSERT INTO custom_board_map_nodes (
                    id, map_id, node_type, item_id, parent_group_id, label, note_text,
                    color, x, y, width, height, z_index, created_at, updated_at
                ) VALUES (?1, ?2, 'group', NULL, NULL, ?3, '', ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10)",
                params![group_node_id, map_id, label, color, gx, gy, gw, gh, now, now],
            )?;

            let temp_key = grp.temp_id.trim().to_string();
            if !temp_key.is_empty() {
                temp_to_node_id.insert(temp_key.clone(), group_node_id.clone());
                group_temp_to_node_id.insert(temp_key, group_node_id);
            }
        }

        // 2. Deduplicate/create items and insert item nodes
        let mut next_item_sort: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM custom_board_items WHERE board_id = ?1",
            params![board.summary.id],
            |row| row.get(0),
        )?;
        let mut ungrouped_idx: usize = 0;

        for (idx, item_node) in draft.items.iter().enumerate() {
            let clean_title = item_node.title.trim();
            if clean_title.is_empty() {
                continue;
            }
            let title_key = clean_title.to_lowercase();

            let resolved_item_id = if let Some(ref eid) = item_node.existing_item_id {
                let trimmed = eid.trim();
                if existing_item_ids.contains(trimmed) {
                    trimmed.to_string()
                } else if let Some(found_by_title) = title_to_item_id.get(&title_key) {
                    found_by_title.clone()
                } else {
                    next_item_sort += 10;
                    let new_item_id = insert_generated_board_item(
                        conn,
                        &board.summary.id,
                        &board.summary.fields,
                        item_node,
                        next_item_sort,
                        &now,
                    )?;
                    existing_item_ids.insert(new_item_id.clone());
                    title_to_item_id.insert(title_key, new_item_id.clone());
                    new_item_id
                }
            } else if let Some(found_by_title) = title_to_item_id.get(&title_key) {
                found_by_title.clone()
            } else {
                next_item_sort += 10;
                let new_item_id = insert_generated_board_item(
                    conn,
                    &board.summary.id,
                    &board.summary.fields,
                    item_node,
                    next_item_sort,
                    &now,
                )?;
                existing_item_ids.insert(new_item_id.clone());
                title_to_item_id.insert(title_key, new_item_id.clone());
                new_item_id
            };

            let parent_group_id = item_node
                .group_temp_id
                .as_deref()
                .map(str::trim)
                .and_then(|gkey| group_temp_to_node_id.get(gkey))
                .cloned();

            let (nx, ny) = if let Some(ref gid) = parent_group_id {
                let child_idx = {
                    let entry = group_child_counts.entry(gid.clone()).or_insert(0);
                    let cur = *entry;
                    *entry += 1;
                    cur
                };
                if is_lr {
                    (24.0, 56.0 + (child_idx as f64) * 124.0)
                } else {
                    (24.0 + (child_idx as f64) * 260.0, 56.0)
                }
            } else {
                let slot = item_node
                    .order_index
                    .and_then(|o| usize::try_from(o).ok())
                    .unwrap_or(ungrouped_idx);
                ungrouped_idx += 1;
                if is_lr {
                    (40.0 + (slot as f64) * 280.0, 540.0)
                } else {
                    (40.0 + (idx % 3) as f64 * 280.0, 40.0 + (slot as f64) * 140.0)
                }
            };

            let node_id = new_id("bnode");
            conn.execute(
                "INSERT INTO custom_board_map_nodes (
                    id, map_id, node_type, item_id, parent_group_id, label, note_text,
                    color, x, y, width, height, z_index, created_at, updated_at
                ) VALUES (?1, ?2, 'item', ?3, ?4, ?5, '', NULL, ?6, ?7, 240.0, 104.0, 10, ?8, ?9)",
                params![
                    node_id,
                    map_id,
                    resolved_item_id,
                    parent_group_id,
                    clean_title,
                    nx,
                    ny,
                    now,
                    now,
                ],
            )?;

            let temp_key = item_node.temp_id.trim().to_string();
            if !temp_key.is_empty() {
                temp_to_node_id.insert(temp_key, node_id);
            }
        }

        // 3. Insert note nodes
        for (idx, note) in draft.notes.iter().enumerate() {
            let parent_group_id = note
                .group_temp_id
                .as_deref()
                .map(str::trim)
                .and_then(|gkey| group_temp_to_node_id.get(gkey))
                .cloned();
            let color = note
                .color
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| Some("#fef3c7".to_string()));
            let (nx, ny) = if let Some(ref gid) = parent_group_id {
                let child_idx = {
                    let entry = group_child_counts.entry(gid.clone()).or_insert(0);
                    let cur = *entry;
                    *entry += 1;
                    cur
                };
                if is_lr {
                    (24.0, 56.0 + (child_idx as f64) * 124.0)
                } else {
                    (24.0 + (child_idx as f64) * 260.0, 56.0)
                }
            } else {
                (40.0 + (idx as f64) * 260.0, 680.0)
            };

            let node_id = new_id("bnode");
            conn.execute(
                "INSERT INTO custom_board_map_nodes (
                    id, map_id, node_type, item_id, parent_group_id, label, note_text,
                    color, x, y, width, height, z_index, created_at, updated_at
                ) VALUES (?1, ?2, 'note', NULL, ?3, ?4, ?5, ?6, ?7, ?8, 230.0, 110.0, 10, ?9, ?10)",
                params![
                    node_id,
                    map_id,
                    parent_group_id,
                    note.label.trim(),
                    note.note_text.trim(),
                    color,
                    nx,
                    ny,
                    now,
                    now,
                ],
            )?;

            let temp_key = note.temp_id.trim().to_string();
            if !temp_key.is_empty() {
                temp_to_node_id.insert(temp_key, node_id);
            }
        }

        // 4. Insert valid, deduplicated edges
        let mut seen_edges: HashSet<(String, String, &'static str)> = HashSet::new();
        for edge in &draft.edges {
            let Some(src_id) = temp_to_node_id.get(edge.source_temp_id.trim()) else {
                continue;
            };
            let Some(dst_id) = temp_to_node_id.get(edge.target_temp_id.trim()) else {
                continue;
            };
            if src_id == dst_id {
                continue;
            }
            let type_str = board_map_edge_type_to_str(edge.edge_type);
            if !seen_edges.insert((src_id.clone(), dst_id.clone(), type_str)) {
                continue;
            }

            let edge_id = new_id("bedge");
            let label = edge.label.as_deref().unwrap_or("").trim();
            let animated = edge.edge_type == BoardMapEdgeType::Order;
            conn.execute(
                "INSERT INTO custom_board_map_edges (
                    id, map_id, source_node_id, target_node_id, edge_type, label,
                    animated, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    edge_id,
                    map_id,
                    src_id,
                    dst_id,
                    type_str,
                    label,
                    i64::from(animated),
                    now,
                    now,
                ],
            )?;
        }

        touch_board_updated_at(conn, &board.summary.id)?;
        Ok(map_id)
    })();

    let final_map_id = match tx_res {
        Ok(mid) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_apply_gen_map;")?;
            mid
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_apply_gen_map; RELEASE SAVEPOINT origicue_apply_gen_map;",
            );
            return Err(err);
        }
    };

    get_board_map(conn, state, &final_map_id)
}

fn insert_generated_board_item(
    conn: &Connection,
    board_id: &str,
    board_fields: &[BoardFieldDef],
    draft_item: &crate::models::GeneratedBoardMapItemNode,
    sort_order: i64,
    now: &str,
) -> AppResult<String> {
    let item_id = new_id("bitem");
    let title: String = draft_item.title.trim().chars().take(200).collect();
    let subtitle = draft_item
        .subtitle
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let summary = draft_item
        .summary
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    let field_values = match draft_item.field_values.as_ref() {
        Some(map) => sanitize_field_values_map(board_fields, map)?,
        None => HashMap::new(),
    };
    let field_values_json = serde_json::to_string(&field_values)?;
    let tags = sanitize_tags(draft_item.tags.as_deref().unwrap_or(&[]));
    let tags_json = serde_json::to_string(&tags)?;

    conn.execute(
        "INSERT INTO custom_board_items (
            id, board_id, title, subtitle, summary, cover_media_path,
            field_values_json, tags_json, linked_knowledge_ids_json,
            pinned, favorite, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, '[]', 0, 0, ?8, ?9, ?10)",
        params![
            item_id,
            board_id,
            title,
            subtitle,
            summary,
            field_values_json,
            tags_json,
            sort_order,
            now,
            now,
        ],
    )?;
    Ok(item_id)
}

/// Loads a board together with all its items and all full map details for export.
pub fn load_board_export_bundle(
    conn: &Connection,
    state: &AppState,
    board_id: &str,
) -> AppResult<(BoardDetail, Vec<BoardItem>, Vec<BoardMapDetail>)> {
    let board = get_board(conn, state, board_id)?;
    let items_res = list_board_items(
        conn,
        state,
        &ListBoardItemsQuery {
            board_id: board.summary.id.clone(),
            limit: Some(MAX_BOARD_ITEMS_LIMIT),
            offset: Some(0),
            ..Default::default()
        },
    )?;

    let mut maps = Vec::with_capacity(board.maps.len());
    for map_summary in &board.maps {
        maps.push(get_board_map(conn, state, &map_summary.id)?);
    }

    Ok((board, items_res.items, maps))
}
