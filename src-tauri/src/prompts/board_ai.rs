//! System prompts, strict JSON Schemas, and Clipboard Bridge prompt builders for
//! manually-triggered AI Board Schema generation and AI Series Map skeleton generation.
//! Owned by `rust-providers`.

use serde_json::{json, Value};

use crate::models::{BoardAiTargetKind, BoardDetail, BoardFieldDef, BoardFieldType, BoardItem};

const MAX_EXISTING_ITEMS_IN_PROMPT: usize = 60;
const MAX_USER_PROMPT_CHARS: usize = 4000;

/// Returns the strict JSON Schema for `GeneratedBoardSchema`
/// (compatible with Gemini Interactions API `response_format.schema`).
pub fn board_schema_output_json_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "description", "icon", "color", "defaultView", "fields", "sampleItems"],
        "properties": {
            "name": {
                "type": "string",
                "description": "Concise Simplified Chinese board name (2-24 characters)."
            },
            "description": {
                "type": "string",
                "description": "1-2 sentence Simplified Chinese description explaining what this DIY board tracks."
            },
            "icon": {
                "type": "string",
                "description": "Lucide icon name in PascalCase (e.g. Film, Coffee, BookOpen, Gamepad2, Tv, Sparkles, Compass, LayoutGrid)."
            },
            "color": {
                "type": "string",
                "description": "Theme hex color like #6366f1, #0ea5e9, #10b981, #f59e0b, #ec4899, or #8b5cf6."
            },
            "defaultView": {
                "type": "string",
                "enum": ["cards", "table", "map"],
                "description": "Recommended default view mode for this board."
            },
            "fields": {
                "type": "array",
                "description": "4 to 8 custom field definitions for this board.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["id", "name", "fieldType", "showOnCard", "sortOrder"],
                    "properties": {
                        "id": {
                            "type": "string",
                            "description": "Stable snake_case ASCII field identifier (e.g. status, watch_count, rating, genre, release_date, source_url)."
                        },
                        "name": {
                            "type": "string",
                            "description": "Concise Simplified Chinese field label."
                        },
                        "fieldType": {
                            "type": "string",
                            "enum": ["select", "counter", "rating", "multiselect", "date", "text", "textarea", "url"]
                        },
                        "options": {
                            "type": "array",
                            "description": "Required non-empty options for select and multiselect fields.",
                            "items": {
                                "type": "object",
                                "additionalProperties": false,
                                "required": ["value", "label", "color"],
                                "properties": {
                                    "value": { "type": "string" },
                                    "label": { "type": "string" },
                                    "color": { "type": "string" }
                                }
                            }
                        },
                        "isPrimaryStatus": {
                            "type": "boolean",
                            "description": "At most ONE select field may set this to true to power completion progress statistics."
                        },
                        "isPrimaryCounter": {
                            "type": "boolean",
                            "description": "At most ONE counter field may set this to true to power quick +1/-1 counters."
                        },
                        "counterUnit": {
                            "type": "string",
                            "description": "Unit suffix for counter fields (e.g. 次, 集, 页, 杯, 小时)."
                        },
                        "counterMax": {
                            "type": "integer",
                            "description": "Optional upper bound for counter fields."
                        },
                        "ratingMax": {
                            "type": "integer",
                            "description": "For rating fields only: 5 or 10."
                        },
                        "placeholder": {
                            "type": "string"
                        },
                        "showOnCard": {
                            "type": "boolean"
                        },
                        "sortOrder": {
                            "type": "integer"
                        }
                    }
                }
            },
            "sampleItems": {
                "type": "array",
                "description": "2 to 4 realistic Chinese example entries illustrating how this board is used.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "subtitle", "summary", "fieldValues", "tags"],
                    "properties": {
                        "title": { "type": "string" },
                        "subtitle": { "type": "string" },
                        "summary": { "type": "string" },
                        "fieldValues": {
                            "type": "object",
                            "description": "Map from field id to sample value matching that field's type. For url fields, ONLY valid https:// or http:// URLs."
                        },
                        "tags": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    }
                }
            }
        }
    })
}

/// Human-readable JSON example for `GeneratedBoardSchema` (used by OpenAI/Anthropic & Clipboard Bridge).
pub fn board_schema_example_json() -> &'static str {
    r##"{
  "name": "手冲咖啡豆品鉴录",
  "description": "记录常喝单品豆的产地、烘焙度、风味笔记与冲煮次数。",
  "icon": "Coffee",
  "color": "#d97706",
  "defaultView": "cards",
  "fields": [
    {
      "id": "status",
      "name": "品鉴状态",
      "fieldType": "select",
      "options": [
        { "value": "wishlist", "label": "想试", "color": "#64748b" },
        { "value": "brewing", "label": "在喝", "color": "#f59e0b" },
        { "value": "finished", "label": "已喝完", "color": "#10b981" }
      ],
      "isPrimaryStatus": true,
      "isPrimaryCounter": false,
      "showOnCard": true,
      "sortOrder": 0
    },
    {
      "id": "brew_count",
      "name": "冲煮杯数",
      "fieldType": "counter",
      "options": [],
      "isPrimaryStatus": false,
      "isPrimaryCounter": true,
      "counterUnit": "杯",
      "showOnCard": true,
      "sortOrder": 1
    },
    {
      "id": "rating",
      "name": "个人评分",
      "fieldType": "rating",
      "options": [],
      "ratingMax": 5,
      "showOnCard": true,
      "sortOrder": 2
    },
    {
      "id": "flavor_notes",
      "name": "风味标签",
      "fieldType": "multiselect",
      "options": [
        { "value": "floral", "label": "花香", "color": "#ec4899" },
        { "value": "citrus", "label": "柑橘", "color": "#f59e0b" },
        { "value": "berry", "label": "莓果", "color": "#8b5cf6" },
        { "value": "nutty", "label": "坚果巧克力", "color": "#b45309" }
      ],
      "showOnCard": true,
      "sortOrder": 3
    },
    {
      "id": "roast_date",
      "name": "烘焙日期",
      "fieldType": "date",
      "options": [],
      "showOnCard": false,
      "sortOrder": 4
    },
    {
      "id": "origin",
      "name": "产地与处理法",
      "fieldType": "text",
      "options": [],
      "placeholder": "如：埃塞俄比亚 耶加雪菲 水洗",
      "showOnCard": true,
      "sortOrder": 5
    },
    {
      "id": "brew_recipe",
      "name": "冲煮参数与笔记",
      "fieldType": "textarea",
      "options": [],
      "showOnCard": false,
      "sortOrder": 6
    },
    {
      "id": "shop_url",
      "name": "烘焙商链接",
      "fieldType": "url",
      "options": [],
      "showOnCard": false,
      "sortOrder": 7
    }
  ],
  "sampleItems": [
    {
      "title": "埃塞俄比亚 · 耶加雪菲 沃卡",
      "subtitle": "浅烘 · 水洗处理",
      "summary": "干香茉莉花与白桃感明显，入口酸质明亮干净，尾韵带蜂蜜甜感。",
      "fieldValues": {
        "status": "brewing",
        "brew_count": 4,
        "rating": 5,
        "flavor_notes": ["floral", "citrus"],
        "roast_date": "2026-03-15",
        "origin": "埃塞俄比亚 耶加雪菲 水洗",
        "brew_recipe": "V60 92℃ 粉水比 1:15，三段注水总时长 2 分 10 秒。"
      },
      "tags": ["浅烘", "手冲单品"]
    }
  ]
}"##
}

/// Returns the strict JSON Schema for `GeneratedBoardMapDraft`
/// (compatible with Gemini Interactions API `response_format.schema`).
pub fn board_map_output_json_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "description", "direction", "groups", "items", "notes", "edges"],
        "properties": {
            "name": {
                "type": "string",
                "description": "Concise Simplified Chinese map name (e.g. 指环王观影顺序导图)."
            },
            "description": {
                "type": "string",
                "description": "1-2 sentence Simplified Chinese description of this series map."
            },
            "direction": {
                "type": "string",
                "enum": ["LR", "TB"],
                "description": "LR for horizontal timeline / chronological flow, TB for vertical tree / hierarchy."
            },
            "groups": {
                "type": "array",
                "description": "Logical phase/arc/trilogy containers.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["tempId", "label"],
                    "properties": {
                        "tempId": { "type": "string" },
                        "label": { "type": "string" },
                        "color": { "type": "string" }
                    }
                }
            },
            "items": {
                "type": "array",
                "description": "Series entries to place on the map (typically 4 to 15 items).",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["tempId", "title", "subtitle", "summary", "fieldValues", "tags", "orderIndex"],
                    "properties": {
                        "tempId": { "type": "string" },
                        "existingItemId": {
                            "type": "string",
                            "description": "If this entry matches an existing item provided in the board context, set its exact id here to reuse it."
                        },
                        "title": { "type": "string" },
                        "subtitle": { "type": "string" },
                        "summary": { "type": "string" },
                        "fieldValues": {
                            "type": "object",
                            "description": "Map of board field id to initial value matching the board's schema."
                        },
                        "tags": {
                            "type": "array",
                            "items": { "type": "string" }
                        },
                        "groupTempId": {
                            "type": "string",
                            "description": "Optional tempId of a group defined in `groups`."
                        },
                        "orderIndex": { "type": "integer" }
                    }
                }
            },
            "notes": {
                "type": "array",
                "description": "Optional sticky notes with viewing/reading tips or milestones.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["tempId", "label", "noteText"],
                    "properties": {
                        "tempId": { "type": "string" },
                        "label": { "type": "string" },
                        "noteText": { "type": "string" },
                        "color": { "type": "string" },
                        "groupTempId": { "type": "string" }
                    }
                }
            },
            "edges": {
                "type": "array",
                "description": "Directed relationship edges connecting valid tempIds from groups/items/notes.",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["sourceTempId", "targetTempId", "edgeType", "label"],
                    "properties": {
                        "sourceTempId": { "type": "string" },
                        "targetTempId": { "type": "string" },
                        "edgeType": {
                            "type": "string",
                            "enum": ["sequel", "prequel", "spinoff", "order", "related", "custom"]
                        },
                        "label": { "type": "string" }
                    }
                }
            }
        }
    })
}

/// Human-readable JSON example for `GeneratedBoardMapDraft`.
pub fn board_map_example_json() -> &'static str {
    r##"{
  "name": "中土世界观影路线图",
  "description": "按故事时间线与正传/前传关系梳理指环王与霍比特人系列。",
  "direction": "LR",
  "groups": [
    { "tempId": "grp-hobbit", "label": "前传 · 霍比特人三部曲", "color": "#f59e0b" },
    { "tempId": "grp-lotr", "label": "正传 · 指环王三部曲", "color": "#10b981" }
  ],
  "items": [
    {
      "tempId": "item-1",
      "existingItemId": null,
      "title": "霍比特人：意外之旅",
      "subtitle": "2012 · 前传第一部",
      "summary": "比尔博随矮人远征孤山，在幽暗洞穴中偶然拾得至尊魔戒。",
      "fieldValues": { "status": "want" },
      "tags": ["奇幻", "中土世界"],
      "groupTempId": "grp-hobbit",
      "orderIndex": 1
    },
    {
      "tempId": "item-2",
      "existingItemId": null,
      "title": "指环王：护戒使者",
      "subtitle": "2001 · 正传第一部",
      "summary": "弗罗多肩负销毁魔戒的使命，九人护戒小队自瑞文戴尔启程。",
      "fieldValues": { "status": "want" },
      "tags": ["奇幻", "经典必看"],
      "groupTempId": "grp-lotr",
      "orderIndex": 2
    }
  ],
  "notes": [
    {
      "tempId": "note-1",
      "label": "观影顺序提示",
      "noteText": "首次观影建议先看指环王正传三部曲，再回看霍比特人前传以保留悬念。",
      "color": "#fef3c7",
      "groupTempId": null
    }
  ],
  "edges": [
    {
      "sourceTempId": "item-1",
      "targetTempId": "item-2",
      "edgeType": "order",
      "label": "时间线衔接"
    }
  ]
}"##
}

/// Builds the system instruction for AI DIY Board Schema generation.
pub fn build_board_schema_system_instruction(include_schema_example: bool) -> String {
    let base = "You are OrigiCue (溯词), an expert personal tracking & DIY board architect.\n\
        Design a clean, practical custom board schema in Simplified Chinese tailored to the user's tracking goal.\n\
        Strict rules:\n\
        1. Return ONLY one valid JSON object (no markdown fences, no prose commentary).\n\
        2. Design 4 to 8 useful fields using ONLY these 8 `fieldType` values:\n\
           `select`, `counter`, `rating`, `multiselect`, `date`, `text`, `textarea`, `url`.\n\
        3. Each field MUST have a unique snake_case ASCII `id` (e.g. `status`, `count`, `rating`, `tags_type`).\n\
        4. At most ONE `select` field may set `isPrimaryStatus: true` (for progress/status bar). Never set `isPrimaryStatus: true` on non-select fields.\n\
        5. At most ONE `counter` field may set `isPrimaryCounter: true` (for quick +1/-1 counters) with a concise Chinese `counterUnit` (e.g. 次, 集, 页, 杯, 小时).\n\
        6. Every `select` and `multiselect` field MUST provide `options` with `{ value, label, color }` using valid `#RRGGBB` hex colors.\n\
        7. For `rating` fields, `ratingMax` MUST be `5` or `10`.\n\
        8. Provide 2 to 4 realistic Chinese `sampleItems` whose `fieldValues` keys match your `fields[].id`. Any `url` field value MUST start with `https://` or `http://` (never `javascript:` or `file:`).\n\
        9. Set `showOnCard: true` only on the 3-4 most important fields so cards remain clean and scannable.";

    if include_schema_example {
        format!(
            "{base}\n\nRequired JSON Output Structure:\n{}",
            board_schema_example_json()
        )
    } else {
        base.to_string()
    }
}

/// Builds the user prompt for AI DIY Board Schema generation.
pub fn build_board_schema_user_prompt(prompt: &str) -> String {
    let cleaned = truncate_chars(prompt.trim(), MAX_USER_PROMPT_CHARS);
    format!(
        "请根据以下个人记录需求，设计一套实用、清晰、开箱即用的 DIY 面板结构（包含自定义字段与 2-4 条逼真的中文示例条目）：\n\n\
         用户需求：{cleaned}\n\n\
         请严格输出符合 JSON Schema 的结构化 JSON，不要附加任何解释性文字。"
    )
}

/// Builds the system instruction for AI Series Map Draft generation.
pub fn build_board_map_system_instruction(include_schema_example: bool) -> String {
    let base = "You are OrigiCue (溯词), an expert curator of visual series maps, timelines, and relationship graphs.\n\
        Generate a structured series map draft in Simplified Chinese for the user's existing DIY board.\n\
        Strict rules:\n\
        1. Return ONLY one valid JSON object (no markdown fences, no commentary).\n\
        2. Choose `direction`: `\"LR\"` for chronological / sequential timelines, or `\"TB\"` for hierarchical / tree structures.\n\
        3. Organize entries cleanly into `groups` (e.g., phases, arcs, trilogies), `items` (4 to 15 key works/entries), optional `notes` (1-3 helpful sticky notes), and directed `edges`.\n\
        4. Every object in `groups`, `items`, and `notes` MUST have a globally unique `tempId` (e.g. `grp-1`, `item-1`, `note-1`).\n\
        5. Every `groupTempId` MUST match a `tempId` declared in `groups` (or be omitted/null).\n\
        6. Every edge's `sourceTempId` and `targetTempId` MUST reference an existing `tempId` in `groups`, `items`, or `notes`, and NEVER form a self-loop.\n\
        7. `edgeType` MUST be one of: `sequel`, `prequel`, `spinoff`, `order`, `related`, `custom`, paired with a crisp Chinese `label` (e.g. 续集, 前传, 衍生, 推荐顺序, 同世界观).\n\
        8. Reuse existing board items whenever a work matches the board's existing item list by setting `existingItemId` to its exact provided ID and keeping the matching title.\n\
        9. Populate each item's `fieldValues` using ONLY field IDs and value formats defined in the target board's schema (any `url` value MUST use `https://` or `http://`).";

    if include_schema_example {
        format!(
            "{base}\n\nRequired JSON Output Structure:\n{}",
            board_map_example_json()
        )
    } else {
        base.to_string()
    }
}

/// Builds the user prompt for AI Series Map Draft generation using the target board's fields and existing items.
pub fn build_board_map_user_prompt(
    board: &BoardDetail,
    existing_items: &[BoardItem],
    prompt: &str,
) -> String {
    let cleaned_prompt = truncate_chars(prompt.trim(), MAX_USER_PROMPT_CHARS);
    let mut sections: Vec<String> = vec![
        format!("目标面板名称：{}", board.summary.name),
    ];

    if !board.summary.description.trim().is_empty() {
        sections.push(format!("面板简介：{}", board.summary.description.trim()));
    }

    if !board.summary.fields.is_empty() {
        let field_lines: Vec<String> = board
            .summary
            .fields
            .iter()
            .map(format_field_def_for_prompt)
            .collect();
        sections.push(format!("面板自定义字段定义：\n{}", field_lines.join("\n")));
    }

    if !existing_items.is_empty() {
        let status_field_id = board
            .summary
            .fields
            .iter()
            .find(|f| f.is_primary_status)
            .map(|f| f.id.as_str());
        let item_lines: Vec<String> = existing_items
            .iter()
            .take(MAX_EXISTING_ITEMS_IN_PROMPT)
            .map(|item| {
                let status_hint = status_field_id
                    .and_then(|fid| item.field_values.get(fid))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| format!("（当前状态: {s}）"))
                    .unwrap_or_default();
                format!("- id: `{}` | 标题: {}{}", item.id, item.title, status_hint)
            })
            .collect();
        sections.push(format!(
            "面板已有条目（如导图包含以下同名作品，请务必填写对应的 `existingItemId` 以避免重复创建）：\n{}",
            item_lines.join("\n")
        ));
    }

    sections.push(format!("用户导图生成需求：{cleaned_prompt}"));
    sections.push("请严格输出符合 JSON Schema 的系列导图草稿 JSON，不要附加任何解释性文字。".to_string());

    sections.join("\n\n")
}

/// Builds a copy-ready Clipboard Bridge prompt for AI Board Schema generation.
pub fn build_clipboard_board_schema_prompt(prompt: &str) -> String {
    let body = build_board_schema_user_prompt(prompt);
    format!(
        "你是 OrigiCue（溯词）DIY 面板结构设计助手。请根据下方需求输出一个严格的 JSON 对象。\n\n\
         【严格要求】\n\
         1. 只输出一个合法 JSON 对象（可用 ```json 代码块包裹，不要输出其他解释文字）。\n\
         2. `fields` 仅允许使用 8 种字段类型：select / counter / rating / multiselect / date / text / textarea / url。\n\
         3. 最多 1 个 select 字段设置 `isPrimaryStatus: true`，最多 1 个 counter 字段设置 `isPrimaryCounter: true`。\n\
         4. `select` 与 `multiselect` 字段必须包含带 `#RRGGBB` 颜色的 `options` 数组。\n\
         5. 提供 2-4 条贴合场景的中文 `sampleItems` 示例条目。\n\n\
         【用户需求】\n\
         {body}\n\n\
         【严格输出 JSON 格式示例】\n\
         ```json\n\
         {schema}\n\
         ```",
        body = body,
        schema = board_schema_example_json(),
    )
}

/// Builds a copy-ready Clipboard Bridge prompt for AI Series Map Draft generation.
pub fn build_clipboard_board_map_prompt(
    board: &BoardDetail,
    existing_items: &[BoardItem],
    prompt: &str,
) -> String {
    let body = build_board_map_user_prompt(board, existing_items, prompt);
    format!(
        "你是 OrigiCue（溯词）系列导图与关系脉络规划助手。请根据下方目标面板与需求输出一个严格的 JSON 对象。\n\n\
         【严格要求】\n\
         1. 只输出一个合法 JSON 对象（可用 ```json 代码块包裹，不要输出其他解释文字）。\n\
         2. `direction` 仅限 `\"LR\"`（横向时间线）或 `\"TB\"`（纵向树状）。\n\
         3. `groups`、`items`、`notes` 中的每个对象都必须拥有全局唯一的 `tempId`。\n\
         4. 每条 `edges` 连线的 `sourceTempId` 与 `targetTempId` 必须指向上述有效 `tempId` 且不可自环。\n\
         5. `edgeType` 仅限：sequel / prequel / spinoff / order / related / custom。\n\
         6. 如作品与「面板已有条目」同名，请在 `existingItemId` 填入对应已有条目 id 以便自动复用去重。\n\n\
         【面板上下文与需求】\n\
         {body}\n\n\
         【严格输出 JSON 格式示例】\n\
         ```json\n\
         {schema}\n\
         ```",
        body = body,
        schema = board_map_example_json(),
    )
}

/// Concise Chinese guidance for the Clipboard Bridge Board AI dialog.
pub fn build_clipboard_board_ai_instructions(target: BoardAiTargetKind) -> String {
    match target {
        BoardAiTargetKind::Schema => {
            "1. 面板设计指令已就绪，请打开您常用的任意 AI 客户端粘贴并发送。\n\
             2. 复制 AI 返回的完整 JSON 回复。\n\
             3. 回到 OrigiCue 粘贴并点击「解析预览」，确认或微调字段后即可一键创建面板。"
                .to_string()
        }
        BoardAiTargetKind::Map => {
            "1. 系列导图指令已就绪（已自动附带当前面板字段与已有条目列表），请粘贴到任意 AI 客户端发送。\n\
             2. 复制 AI 返回的完整 JSON 回复。\n\
             3. 回到 OrigiCue 粘贴并点击「解析预览」，核对分组、同名复用项与连线后再一键应用到画布。"
                .to_string()
        }
    }
}

fn format_field_def_for_prompt(field: &BoardFieldDef) -> String {
    let type_label = match field.field_type {
        BoardFieldType::Select => "select",
        BoardFieldType::Counter => "counter",
        BoardFieldType::Rating => "rating",
        BoardFieldType::Multiselect => "multiselect",
        BoardFieldType::Date => "date",
        BoardFieldType::Text => "text",
        BoardFieldType::Textarea => "textarea",
        BoardFieldType::Url => "url",
    };

    let mut extras = Vec::new();
    if field.is_primary_status {
        extras.push("主状态".to_string());
    }
    if field.is_primary_counter {
        extras.push("主计数器".to_string());
    }
    if !field.options.is_empty() {
        let opts: Vec<String> = field
            .options
            .iter()
            .take(12)
            .map(|o| format!("{}({})", o.value, o.label))
            .collect();
        extras.push(format!("可选值: [{}]", opts.join(", ")));
    }
    if let Some(unit) = field.counter_unit.as_deref().filter(|s| !s.trim().is_empty()) {
        extras.push(format!("单位: {}", unit.trim()));
    }
    if let Some(max) = field.rating_max {
        extras.push(format!("满分: {max}"));
    }

    if extras.is_empty() {
        format!("- id: `{}` | 名称: {} | 类型: {}", field.id, field.name, type_label)
    } else {
        format!(
            "- id: `{}` | 名称: {} | 类型: {} | {}",
            field.id,
            field.name,
            type_label,
            extras.join("；")
        )
    }
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let head: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}
