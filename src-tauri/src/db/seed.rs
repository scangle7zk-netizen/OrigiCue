//! First-launch idempotent seeding for default `app_settings`, 6 built-in providers,
//! 7 default knowledge categories (V1), and starter Chinese projects/prompts.
//! Owned by `rust-core`.

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;
use crate::models::{
    AppSettings, ProjectCategory, ProjectLicense, ProjectVisibility, PromptModality,
    PromptSourceType, ProviderKind, ReverseStructuredTags, ReverseTargetPresets,
    DEFAULT_GEMINI_MODEL, PROVIDER_ID_ANTHROPIC, PROVIDER_ID_CLI, PROVIDER_ID_CLIPBOARD,
    PROVIDER_ID_GEMINI, PROVIDER_ID_MOCK, PROVIDER_ID_OPENAI,
};

use super::{
    project_category_to_str, project_license_to_str, project_visibility_to_str,
    prompt_modality_to_str, prompt_source_type_to_str, provider_kind_to_str, style_bias_to_str,
    theme_mode_to_str, ui_mode_to_str,
};

const SEED_FLAG_KEY: &str = "initial_seed_v1";
const KNOWLEDGE_CATEGORIES_SEED_FLAG_KEY: &str = "knowledge_categories_seed_v2";
const CUSTOM_BOARDS_SEED_FLAG_KEY: &str = "custom_boards_seed_v7";

struct BuiltinProviderSeed {
    id: &'static str,
    name: &'static str,
    kind: ProviderKind,
    enabled: bool,
    base_url: Option<&'static str>,
    default_model: &'static str,
    available_models: &'static [&'static str],
    timeout_sec: i64,
}

struct DefaultKnowledgeCategorySeed {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    color: &'static str,
    sort: i32,
}

const DEFAULT_KNOWLEDGE_CATEGORIES: &[DefaultKnowledgeCategorySeed] = &[
    DefaultKnowledgeCategorySeed {
        id: "kcat-product-ideas",
        name: "产品与点子",
        icon: "lightbulb",
        color: "#f59e0b",
        sort: 10,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-tech-dev",
        name: "技术与开发",
        icon: "code",
        color: "#3b82f6",
        sort: 20,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-visual-design",
        name: "视觉与设计",
        icon: "palette",
        color: "#ec4899",
        sort: 30,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-ai-prompts",
        name: "AI 提示词",
        icon: "sparkles",
        color: "#8b5cf6",
        sort: 40,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-articles-tools",
        name: "文章与工具",
        icon: "globe",
        color: "#10b981",
        sort: 50,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-learning-notes",
        name: "学习摘录",
        icon: "book-open",
        color: "#06b6d4",
        sort: 60,
    },
    DefaultKnowledgeCategorySeed {
        id: "kcat-thoughts-todo",
        name: "随想待办",
        icon: "check-square",
        color: "#64748b",
        sort: 70,
    },
];

const BUILTIN_PROVIDERS: &[BuiltinProviderSeed] = &[
    BuiltinProviderSeed {
        id: PROVIDER_ID_MOCK,
        name: "内置 Mock（离线演示）",
        kind: ProviderKind::Mock,
        enabled: true,
        base_url: None,
        default_model: "mock-v1",
        available_models: &["mock-v1", "mock-vision-v1", "mock-video-v1"],
        timeout_sec: 30,
    },
    BuiltinProviderSeed {
        id: PROVIDER_ID_GEMINI,
        name: "Google Gemini",
        kind: ProviderKind::Gemini,
        enabled: true,
        base_url: Some("https://generativelanguage.googleapis.com"),
        default_model: DEFAULT_GEMINI_MODEL,
        available_models: &[
            "gemini-4-hydrogen",
            "gemini-helium",
            "gemini-4-neon",
            "gemini-4-carbon",
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite",
        ],
        timeout_sec: 90,
    },
    BuiltinProviderSeed {
        id: PROVIDER_ID_OPENAI,
        name: "OpenAI 兼容接口",
        kind: ProviderKind::OpenaiCompatible,
        enabled: true,
        base_url: Some("https://api.openai.com/v1"),
        default_model: "gpt-4o-mini",
        available_models: &["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini"],
        timeout_sec: 90,
    },
    BuiltinProviderSeed {
        id: PROVIDER_ID_ANTHROPIC,
        name: "Anthropic Claude",
        kind: ProviderKind::Anthropic,
        enabled: true,
        base_url: Some("https://api.anthropic.com"),
        default_model: "claude-sonnet-4-20250514",
        available_models: &["claude-sonnet-4-20250514", "claude-3-7-sonnet-latest"],
        timeout_sec: 90,
    },
    BuiltinProviderSeed {
        id: PROVIDER_ID_CLIPBOARD,
        name: "剪贴板人工桥接",
        kind: ProviderKind::ClipboardBridge,
        enabled: true,
        base_url: None,
        default_model: "manual-clipboard",
        available_models: &["manual-clipboard"],
        timeout_sec: 30,
    },
    BuiltinProviderSeed {
        id: PROVIDER_ID_CLI,
        name: "本地 CLI 桥接（实验性）",
        kind: ProviderKind::CliBridge,
        enabled: false,
        base_url: None,
        default_model: "local-cli",
        available_models: &["local-cli"],
        timeout_sec: 120,
    },
];

/// Seeds singleton settings, 6 built-in providers, 7 default knowledge categories (once),
/// starter projects (first launch only), and 1 demo custom board with series map (once).
pub fn seed_defaults(conn: &Connection) -> AppResult<()> {
    let now = Utc::now().to_rfc3339();
    seed_app_settings(conn, &now)?;
    seed_builtin_providers(conn, &now)?;
    seed_knowledge_categories_once(conn, &now)?;
    seed_starter_projects_once(conn, &now)?;
    seed_custom_boards_once(conn, &now)?;
    Ok(())
}

fn seed_app_settings(conn: &Connection, now: &str) -> AppResult<()> {
    let defaults = AppSettings::default();
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (
            id,
            image_provider_id,
            image_model,
            video_provider_id,
            video_model,
            default_style_bias,
            max_video_size_mb,
            max_video_duration_sec,
            video_keyframe_count,
            ffmpeg_custom_path,
            minimize_to_tray_on_close,
            global_shortcut,
            theme,
            default_project_id,
            enable_experimental_cli_bridge,
            default_organize_provider_id,
            default_organize_model,
            dropzone_enabled,
            ui_mode,
            auto_check_updates,
            update_endpoint_url,
            skipped_update_version,
            last_update_check_at,
            knowledge_ctrl_drag_select,
            knowledge_shift_range_select,
            knowledge_quick_trash_visible,
            updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)",
        params![
            "default",
            defaults.image_provider_id,
            defaults.image_model,
            defaults.video_provider_id,
            defaults.video_model,
            style_bias_to_str(defaults.default_style_bias),
            i64::from(defaults.max_video_size_mb),
            i64::from(defaults.max_video_duration_sec),
            i64::from(defaults.video_keyframe_count),
            defaults.ffmpeg_custom_path,
            i64::from(defaults.minimize_to_tray_on_close),
            defaults.global_shortcut,
            theme_mode_to_str(defaults.theme),
            defaults.default_project_id,
            i64::from(defaults.enable_experimental_cli_bridge),
            defaults.default_organize_provider_id,
            defaults.default_organize_model,
            i64::from(defaults.dropzone_enabled),
            ui_mode_to_str(defaults.ui_mode),
            i64::from(defaults.auto_check_updates),
            defaults.update_endpoint_url,
            defaults.skipped_update_version,
            defaults.last_update_check_at,
            i64::from(defaults.knowledge_ctrl_drag_select),
            i64::from(defaults.knowledge_shift_range_select),
            i64::from(defaults.knowledge_quick_trash_visible),
            now,
        ],
    )?;
    Ok(())
}

fn seed_builtin_providers(conn: &Connection, now: &str) -> AppResult<()> {
    for item in BUILTIN_PROVIDERS {
        let models_json = serde_json::to_string(item.available_models)?;
        conn.execute(
            "INSERT OR IGNORE INTO provider_configs (
                id,
                name,
                kind,
                builtin,
                enabled,
                base_url,
                default_model,
                available_models_json,
                timeout_sec,
                cli_command,
                cli_args_template_json,
                extra_headers_json,
                updated_at
            ) VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?7, ?8, NULL, NULL, NULL, ?9)",
            params![
                item.id,
                item.name,
                provider_kind_to_str(item.kind),
                i64::from(item.enabled),
                item.base_url,
                item.default_model,
                models_json,
                item.timeout_sec,
                now,
            ],
        )?;
    }
    Ok(())
}

/// Seeds the 7 default starter knowledge categories once on v2 initialization.
/// All 7 default categories use `builtin = 0` so users may freely edit, reorder, or delete them.
fn seed_knowledge_categories_once(conn: &Connection, now: &str) -> AppResult<()> {
    let flag: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = ?1",
            params![KNOWLEDGE_CATEGORIES_SEED_FLAG_KEY],
            |row| row.get(0),
        )
        .optional()?;

    if flag.is_some() {
        return Ok(());
    }

    conn.execute_batch("SAVEPOINT origicue_seed_kcat;")?;
    let tx_res = (|| -> AppResult<()> {
        for cat in DEFAULT_KNOWLEDGE_CATEGORIES {
            conn.execute(
                "INSERT OR IGNORE INTO knowledge_categories (
                    id, name, icon, color, sort, builtin, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
                params![cat.id, cat.name, cat.icon, cat.color, cat.sort, now, now],
            )?;
        }
        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value, updated_at) VALUES (?1, '1', ?2)",
            params![KNOWLEDGE_CATEGORIES_SEED_FLAG_KEY, now],
        )?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_seed_kcat;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_seed_kcat; RELEASE SAVEPOINT origicue_seed_kcat;",
            );
            Err(err)
        }
    }
}

fn seed_starter_projects_once(conn: &Connection, now: &str) -> AppResult<()> {
    let flag: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = ?1",
            params![SEED_FLAG_KEY],
            |row| row.get(0),
        )
        .optional()?;

    if flag.is_some() {
        return Ok(());
    }

    let project_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
    if project_count > 0 {
        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value, updated_at) VALUES (?1, '1', ?2)",
            params![SEED_FLAG_KEY, now],
        )?;
        return Ok(());
    }

    conn.execute_batch("SAVEPOINT origicue_initial_seed;")?;
    let seed_result = (|| -> AppResult<()> {
        insert_cinematic_starter_project(conn, now)?;
        insert_agent_starter_project(conn, now)?;
        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value, updated_at) VALUES (?1, '1', ?2)",
            params![SEED_FLAG_KEY, now],
        )?;
        Ok(())
    })();

    match seed_result {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_initial_seed;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_initial_seed; RELEASE SAVEPOINT origicue_initial_seed;",
            );
            Err(err)
        }
    }
}

fn insert_cinematic_starter_project(conn: &Connection, now: &str) -> AppResult<()> {
    let project_id = "seed-proj-cinematic-starter";
    let project_tags = serde_json::to_string(&["写实摄影", "电影光影", "变量模板", "示例项目"])?;
    let readme = r"# OrigiCue 影视与写实分镜提示词库

本示例项目由 **OrigiCue 溯词桌面版** 首次启动时自动创建，零配置即可体验核心工作流：

1. **变量填空工坊**：打开任意提示词，右侧将自动识别 `{{主体人物}}`、`{{场景地点}}` 等占位符，实时替换并一键复制。
2. **版本对比与回滚**：在「电影级雨夜人像摄影模板」中已预置 `v1` 与 `v2` 两个演进版本，可直接体验左右 Diff 对比与无损回滚。
3. **一键反推归档**：在反推工作台使用内置 Mock 或任意模型生成提示词后，可直接归档到本项目。
";

    conn.execute(
        "INSERT INTO projects (
            id, name, slug, description, readme, cover_media_path,
            category, tags_json, visibility, is_open_source, license,
            created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8, 1, ?9, ?10, ?11)",
        params![
            project_id,
            "OrigiCue 影视与写实分镜提示词库",
            "origicue-cinematic-starter",
            "预置双语提示词示例库，包含 {{变量}} 占位符、多版本 Diff 历史与目标平台预设，开箱即用。",
            readme,
            project_category_to_str(ProjectCategory::AiArt),
            project_tags,
            project_visibility_to_str(ProjectVisibility::Private),
            project_license_to_str(ProjectLicense::CcBy4),
            now,
            now,
        ],
    )?;

    // Prompt 1: Image prompt with {{变量}} and 2 versions (v1 + v2) for Diff & Rollback demo
    let prompt_1_id = "seed-prompt-portrait-template";
    let prompt_1_tags = serde_json::to_string(&["人像摄影", "变量模板", "电影感", "胶片"])?;
    conn.execute(
        "INSERT INTO prompts (
            id, project_id, title, modality, target_model, tags_json, source_type, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            prompt_1_id,
            project_id,
            "电影级雨夜人像摄影模板（含变量）",
            prompt_modality_to_str(PromptModality::Image),
            "Midjourney v6.1 / Flux",
            prompt_1_tags,
            prompt_source_type_to_str(PromptSourceType::ReverseImage),
            now,
            now,
        ],
    )?;

    let v1_tags = ReverseStructuredTags {
        subject: Some("{{主体人物}}在雨夜街头回眸的特写肖像".to_string()),
        style: Some("写实电影剧照风格，35mm 胶片摄影".to_string()),
        composition: Some("三分法半身特写，浅景深虚化背景".to_string()),
        lighting: Some("{{光线氛围}}，潮湿街道反射霓虹光斑".to_string()),
        color: Some("冷青阴影与暖琥珀高光对比".to_string()),
        camera_motion: Some("静态机位，{{镜头焦段}} 定焦镜头".to_string()),
        quality: Some("皮肤纹理清晰，自然散景，高动态范围".to_string()),
        material: Some("湿润风衣织物、雨滴反光、磨砂玻璃质感".to_string()),
        mood: Some("克制、孤独、富有故事张力".to_string()),
        environment: Some("{{场景地点}}，细雨蒙蒙的夜间街道".to_string()),
    };
    let v1_presets = ReverseTargetPresets {
        midjourney: Some(
            "Cinematic 35mm film portrait of {{主体人物}} at {{场景地点}}, {{光线氛围}}, shot on {{镜头焦段}} lens, shallow depth of field, wet street neon reflections, natural skin texture --ar 3:4 --style raw --v 6.1"
                .to_string(),
        ),
        stable_diffusion: Some(
            "cinematic film still, photorealistic portrait of {{主体人物}}, {{场景地点}}, {{光线氛围}}, {{镜头焦段}}, shallow depth of field, wet reflections, detailed fabric texture, masterpiece"
                .to_string(),
        ),
        sora: None,
        veo: None,
    };

    conn.execute(
        "INSERT INTO prompt_versions (
            id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
            structured_tags_json, target_presets_json, media_path, thumbnail_path,
            provider_id, model_used, changelog, created_at
        ) VALUES (?1, ?2, 1, ?3, ?4, ?5, '', ?6, ?7, NULL, NULL, ?8, 'mock-v1', ?9, ?10)",
        params![
            "seed-pv-portrait-v1",
            prompt_1_id,
            "Cinematic 35mm film portrait of {{主体人物}} standing in {{场景地点}} during a light rain at night, illuminated by {{光线氛围}}, captured with a {{镜头焦段}} prime lens, shallow depth of field, wet asphalt reflections, realistic skin texture and fabric details.",
            "电影级 35mm 胶片人像，{{主体人物}}置身于细雨夜色中的{{场景地点}}，被{{光线氛围}}勾勒出层次感，使用{{镜头焦段}}定焦镜头拍摄，浅景深柔和虚化背景，潮湿路面映出点点光斑，真实肌肤肌理与服饰材质细节。",
            "cartoon, anime, plastic skin, over-saturated, blurry face, distorted hands, watermark, text, logo",
            serde_json::to_string(&v1_tags)?,
            serde_json::to_string(&v1_presets)?,
            PROVIDER_ID_MOCK,
            "初始版本：建立含 {{主体人物}} / {{场景地点}} / {{光线氛围}} / {{镜头焦段}} 占位符的基准人像提示词",
            now,
        ],
    )?;

    let v2_tags = ReverseStructuredTags {
        color: Some("{{胶片色调}}，高光柔和滚降，暗部保有细节".to_string()),
        quality: Some("Kodak Vision3 500T 细腻银盐颗粒、发丝轮廓光、真实光学暗角".to_string()),
        ..v1_tags
    };
    let v2_presets = ReverseTargetPresets {
        midjourney: Some(
            "Anamorphic 35mm Kodak Vision3 500T film portrait of {{主体人物}} at {{场景地点}}, {{光线氛围}}, {{胶片色调}}, rim light on hair, rain-slicked reflections, {{镜头焦段}} lens --ar 3:4 --style raw --v 6.1"
                .to_string(),
        ),
        stable_diffusion: Some(
            "anamorphic cinematic film still, Kodak Vision3 500T grain, photorealistic portrait of {{主体人物}} in {{场景地点}}, {{光线氛围}}, {{胶片色调}}, delicate hair rim light, {{镜头焦段}}, tactile wet trench coat"
                .to_string(),
        ),
        sora: None,
        veo: None,
    };

    conn.execute(
        "INSERT INTO prompt_versions (
            id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
            structured_tags_json, target_presets_json, media_path, thumbnail_path,
            provider_id, model_used, changelog, created_at
        ) VALUES (?1, ?2, 2, ?3, ?4, ?5, '', ?6, ?7, NULL, NULL, ?8, 'mock-v1', ?9, ?10)",
        params![
            "seed-pv-portrait-v2",
            prompt_1_id,
            "Anamorphic 35mm Kodak Vision3 500T film still portrait of {{主体人物}} pausing in {{场景地点}} under gentle night rain, sculpted by {{光线氛围}} with delicate rim lighting on hair and shoulders, {{胶片色调}} color grading, shot on {{镜头焦段}} lens, tactile wet fabric, subtle film grain and natural bokeh.",
            "变形宽银幕 Kodak Vision3 500T 电影剧照人像，{{主体人物}}驻足于微雨夜色的{{场景地点}}，{{光线氛围}}在发丝与肩部形成柔和轮廓光，整体呈现{{胶片色调}}调色，使用{{镜头焦段}}镜头拍摄，湿润布料肌理分明，带有细腻银盐胶片颗粒与自然焦外散景。",
            "cartoon, anime, waxy plastic skin, harsh HDR, oversharpened, extra fingers, watermark, subtitles, lowres",
            serde_json::to_string(&v2_tags)?,
            serde_json::to_string(&v2_presets)?,
            PROVIDER_ID_MOCK,
            "精修版本：增加 Kodak Vision3 500T 胶片颗粒、轮廓逆光细节及 {{胶片色调}} 变量",
            now,
        ],
    )?;

    // Prompt 2: Video reverse prompt with {{变量}}
    let prompt_2_id = "seed-prompt-video-dolly";
    let prompt_2_tags = serde_json::to_string(&["视频反推", "推轨运镜", "电影调度", "变量模板"])?;
    conn.execute(
        "INSERT INTO prompts (
            id, project_id, title, modality, target_model, tags_json, source_type, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            prompt_2_id,
            project_id,
            "宽银幕推轨长镜头视频模板",
            prompt_modality_to_str(PromptModality::Video),
            "Veo / Sora",
            prompt_2_tags,
            prompt_source_type_to_str(PromptSourceType::ReverseVideo),
            now,
            now,
        ],
    )?;

    let video_tags = ReverseStructuredTags {
        subject: Some("{{核心场景}}中的纵深空间与缓慢移动的人物剪影".to_string()),
        style: Some("院线级变形宽银幕电影实拍".to_string()),
        composition: Some("2.39:1 宽银幕中心对称引导线构图".to_string()),
        lighting: Some("{{时间氛围}}下的体积光束与层次阴影".to_string()),
        color: Some("青橙低饱和电影调色".to_string()),
        camera_motion: Some("{{运镜方式}}，匀速稳定推进，无手持抖动".to_string()),
        quality: Some("24fps 电影帧率，自然动态模糊，无闪烁畸变".to_string()),
        material: Some("清水混凝土、金属拉丝反光与轻薄雾气".to_string()),
        mood: Some("史诗感、克制、富有沉浸叙事张力".to_string()),
        environment: Some("{{核心场景}}，空气中漂浮微尘与薄雾".to_string()),
    };
    let video_presets = ReverseTargetPresets {
        midjourney: Some(
            "Anamorphic 2.39:1 cinema frame of {{核心场景}} during {{时间氛围}}, volumetric light shafts, mist, architectural symmetry --ar 21:9 --style raw --v 6.1"
                .to_string(),
        ),
        stable_diffusion: None,
        sora: Some(
            "A continuous 24fps cinematic shot in {{核心场景}} during {{时间氛围}}. Camera performs {{运镜方式}} smoothly along architectural leading lines while volumetric light cuts through subtle mist."
                .to_string(),
        ),
        veo: Some(
            "Theatrical anamorphic sequence at {{核心场景}} in {{时间氛围}}, steady {{运镜方式}} revealing layered depth, soft atmospheric haze, realistic motion blur, 24fps."
                .to_string(),
        ),
    };

    conn.execute(
        "INSERT INTO prompt_versions (
            id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
            structured_tags_json, target_presets_json, media_path, thumbnail_path,
            provider_id, model_used, changelog, created_at
        ) VALUES (?1, ?2, 1, ?3, ?4, ?5, '', ?6, ?7, NULL, NULL, ?8, 'mock-v1', ?9, ?10)",
        params![
            "seed-pv-video-v1",
            prompt_2_id,
            "Anamorphic widescreen 24fps cinema sequence inside {{核心场景}} during {{时间氛围}}, executing a steady {{运镜方式}} along strong architectural leading lines, volumetric light beams piercing delicate haze, rich teal-and-amber tonal depth, natural motion blur.",
            "24fps 变形宽银幕电影长镜头，画面呈现{{时间氛围}}中的{{核心场景}}，摄影机沿建筑引导线平稳执行{{运镜方式}}，体积光束穿透空气薄雾，青橙电影调色与自然动态模糊层次分明。",
            "shaky handheld camera, jitter, morphing geometry, flickering lights, subtitles, watermark",
            serde_json::to_string(&video_tags)?,
            serde_json::to_string(&video_presets)?,
            PROVIDER_ID_MOCK,
            "初始版本：视频运镜与光影反推示例模板",
            now,
        ],
    )?;

    Ok(())
}

fn insert_agent_starter_project(conn: &Connection, now: &str) -> AppResult<()> {
    let project_id = "seed-proj-agent-prompts";
    let project_tags = serde_json::to_string(&["Agent", "System Prompt", "结构化输出"])?;
    let readme = "# AI Agent 结构化系统提示词工坊\n\n集中管理与版本化研发工作流中的 System Prompt，支持 `{{变量}}` 参数化复用与 Markdown/JSON 一键导出。\n";

    conn.execute(
        "INSERT INTO projects (
            id, name, slug, description, readme, cover_media_path,
            category, tags_json, visibility, is_open_source, license,
            created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8, 1, ?9, ?10, ?11)",
        params![
            project_id,
            "AI Agent 结构化系统提示词工坊",
            "agent-system-prompt-kit",
            "面向研发与内容工作流的系统提示词模板集合，演示 SYSTEM 模态与参数化变量替换。",
            readme,
            project_category_to_str(ProjectCategory::AgentDev),
            project_tags,
            project_visibility_to_str(ProjectVisibility::Private),
            project_license_to_str(ProjectLicense::Mit),
            now,
            now,
        ],
    )?;

    let prompt_id = "seed-prompt-system-reviewer";
    let prompt_tags = serde_json::to_string(&["系统提示词", "代码审查", "变量模板"])?;
    conn.execute(
        "INSERT INTO prompts (
            id, project_id, title, modality, target_model, tags_json, source_type, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            prompt_id,
            project_id,
            "资深架构评审 System Prompt 模板",
            prompt_modality_to_str(PromptModality::System),
            "Gemini 4 Hydrogen / Claude Sonnet",
            prompt_tags,
            prompt_source_type_to_str(PromptSourceType::Manual),
            now,
            now,
        ],
    )?;

    let system_prompt = "你是一名资深的{{角色定位}}。请严格围绕以下维度进行深入评审：{{审查维度}}。\n输出要求：\n1. 结论先行，按风险等级（高/中/低）分组；\n2. 每条问题给出具体位置、根因分析与最小可行修复建议；\n3. 最终以{{输出格式}}呈现，避免空泛描述。";

    conn.execute(
        "INSERT INTO prompt_versions (
            id, prompt_id, version_number, prompt_en, prompt_zh, negative_prompt, system_prompt,
            structured_tags_json, target_presets_json, media_path, thumbnail_path,
            provider_id, model_used, changelog, created_at
        ) VALUES (?1, ?2, 1, ?3, ?4, '', ?5, '{}', NULL, NULL, NULL, NULL, NULL, ?6, ?7)",
        params![
            "seed-pv-system-v1",
            prompt_id,
            "You are a principal {{角色定位}}. Conduct a focused review covering: {{审查维度}}. Prioritize actionable findings grouped by severity and return the final report in {{输出格式}}.",
            "请以资深{{角色定位}}身份，围绕{{审查维度}}给出结构化评审意见，并按{{输出格式}}输出。",
            system_prompt,
            "初始版本：结构化 Agent System Prompt 示例",
            now,
        ],
    )?;

    Ok(())
}

/// Seeds 1 rich demo board ("观影记录示例") with 6 series movie items and 1 Middle-earth
/// watch-order map (groups + item nodes + note node + typed edges) once on v7 migration.
/// Deleting the demo board will never resurrect it thanks to the `app_meta` guard.
fn seed_custom_boards_once(conn: &Connection, now: &str) -> AppResult<()> {
    let flag: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = ?1",
            params![CUSTOM_BOARDS_SEED_FLAG_KEY],
            |row| row.get(0),
        )
        .optional()?;

    if flag.is_some() {
        return Ok(());
    }

    let board_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM custom_boards", [], |row| row.get(0))?;
    if board_count > 0 {
        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value, updated_at) VALUES (?1, '1', ?2)",
            params![CUSTOM_BOARDS_SEED_FLAG_KEY, now],
        )?;
        return Ok(());
    }

    conn.execute_batch("SAVEPOINT origicue_seed_boards_v7;")?;
    let tx_res = (|| -> AppResult<()> {
        let movies_tpl = super::boards_repo::builtin_board_templates()
            .into_iter()
            .find(|t| t.id == crate::models::BoardTemplateId::Movies)
            .expect("movies template exists");
        let fields_json = serde_json::to_string(&movies_tpl.fields)?;

        let board_id = "seed-board-movies-demo";
        conn.execute(
            "INSERT INTO custom_boards (
                id, name, description, icon, color, template_id, default_view,
                fields_json, sort_order, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'movies', 'cards', ?6, 10, ?7, ?8)",
            params![
                board_id,
                "观影记录示例",
                "开箱可体验的自定义 DIY 面板示例：包含观影状态、观看次数计数、五星评分、类型标签、导演年份与系列观影路线导图（可自由编辑或删除）。",
                movies_tpl.icon,
                movies_tpl.color,
                fields_json,
                now,
                now,
            ],
        )?;

        struct SeedMovie {
            id: &'static str,
            title: &'static str,
            subtitle: &'static str,
            summary: &'static str,
            fields_json: &'static str,
            tags_json: &'static str,
            pinned: i64,
            favorite: i64,
            sort_order: i64,
        }

        let movies = [
            SeedMovie {
                id: "seed-bitem-lotr-1",
                title: "指环王：护戒使者",
                subtitle: "The Fellowship of the Ring (2001)",
                summary: "中土史诗开篇，夏尔启程与护戒小队集结，实景美术与配乐巅峰。",
                fields_json: r#"{"status":"watched","watch_count":3,"rating":5,"genres":["奇幻","剧情"],"watched_date":"2026-01-12","director_year":"彼得·杰克逊 / 2001","review":"加长版细节极其丰满，霍比屯配乐一响瞬间代入。"}"#,
                tags_json: r#"["中土世界","史诗奇幻","加长版必看"]"#,
                pinned: 1,
                favorite: 1,
                sort_order: 10,
            },
            SeedMovie {
                id: "seed-bitem-lotr-2",
                title: "指环王：双塔奇兵",
                subtitle: "The Two Towers (2002)",
                summary: "三线并行叙事，圣盔谷雨夜攻防战堪称影史冷兵器战争标杆。",
                fields_json: r#"{"status":"watched","watch_count":2,"rating":5,"genres":["奇幻","动作"],"watched_date":"2026-01-18","director_year":"彼得·杰克逊 / 2002","review":"咕噜的人格分裂表演与圣盔谷黎明援军百看不厌。"}"#,
                tags_json: r#"["中土世界","战争史诗"]"#,
                pinned: 0,
                favorite: 1,
                sort_order: 20,
            },
            SeedMovie {
                id: "seed-bitem-lotr-3",
                title: "指环王：王者无敌",
                subtitle: "The Return of the King (2003)",
                summary: "佩兰诺平原洛汗骑兵冲锋与末日火山终章，横扫 11 项奥斯卡。",
                fields_json: r#"{"status":"watched","watch_count":2,"rating":5,"genres":["奇幻","剧情"],"watched_date":"2026-01-25","director_year":"彼得·杰克逊 / 2003","review":"灰港离别余韵悠长，三部曲连看体验无可替代。"}"#,
                tags_json: r#"["中土世界","奥斯卡最佳影片"]"#,
                pinned: 0,
                favorite: 1,
                sort_order: 30,
            },
            SeedMovie {
                id: "seed-bitem-hobbit-1",
                title: "霍比特人：意外之旅",
                subtitle: "The Hobbit: An Unexpected Journey (2012)",
                summary: "正传 60 年前，比尔博随矮人远征队踏上收复孤山之旅并偶得至尊魔戒。",
                fields_json: r#"{"status":"watching","watch_count":1,"rating":4,"genres":["奇幻","动作"],"watched_date":"2026-02-02","director_year":"彼得·杰克逊 / 2012","review":"节奏更偏冒险童话，建议在看完正传三部曲后再补。"}"#,
                tags_json: r#"["中土世界","前传"]"#,
                pinned: 0,
                favorite: 0,
                sort_order: 40,
            },
            SeedMovie {
                id: "seed-bitem-dune-1",
                title: "沙丘",
                subtitle: "Dune: Part One (2021)",
                summary: "丹尼斯·维伦纽瓦巨物美学代表作，厄拉科斯星球的权谋与命运启示。",
                fields_json: r#"{"status":"watched","watch_count":2,"rating":5,"genres":["科幻","剧情"],"watched_date":"2026-02-10","director_year":"丹尼斯·维伦纽瓦 / 2021","review":"IMAX 视听沉浸感极强，构图与低频声场极具压迫感。"}"#,
                tags_json: r#"["硬核科幻","巨物美学","IMAX"]"#,
                pinned: 0,
                favorite: 1,
                sort_order: 50,
            },
            SeedMovie {
                id: "seed-bitem-dune-2",
                title: "沙丘 2",
                subtitle: "Dune: Part Two (2024)",
                summary: "保罗融入弗雷曼人骑乘沙虫崛起，宗教预言与权力代价的宏大变奏。",
                fields_json: r#"{"status":"wishlist","watch_count":0,"rating":5,"genres":["科幻","动作"],"director_year":"丹尼斯·维伦纽瓦 / 2024","review":"计划周末二刷 IMAX 厅重点拆解黑白竞技场布光。"}"#,
                tags_json: r#"["硬核科幻","视觉参考"]"#,
                pinned: 0,
                favorite: 0,
                sort_order: 60,
            },
        ];

        for movie in movies {
            conn.execute(
                "INSERT INTO custom_board_items (
                    id, board_id, title, subtitle, summary, cover_media_path,
                    field_values_json, tags_json, linked_knowledge_ids_json,
                    pinned, favorite, sort_order, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, '[]', ?8, ?9, ?10, ?11, ?12)",
                params![
                    movie.id,
                    board_id,
                    movie.title,
                    movie.subtitle,
                    movie.summary,
                    movie.fields_json,
                    movie.tags_json,
                    movie.pinned,
                    movie.favorite,
                    movie.sort_order,
                    now,
                    now,
                ],
            )?;
        }

        // Demo map: Middle-earth recommended watch order
        let map_id = "seed-bmap-middle-earth";
        conn.execute(
            "INSERT INTO custom_board_maps (
                id, board_id, name, description, direction, viewport_json, sort_order, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, 'LR', NULL, 10, ?5, ?6)",
            params![
                map_id,
                board_id,
                "中土世界推荐观影路线",
                "按「先看正传三部曲，再补前传《霍比特人》」组织的系列关系导图，节点状态与主面板实时同步。",
                now,
                now,
            ],
        )?;

        // Group nodes
        conn.execute(
            "INSERT INTO custom_board_map_nodes (
                id, map_id, node_type, item_id, parent_group_id, label, note_text,
                color, x, y, width, height, z_index, created_at, updated_at
            ) VALUES (?1, ?2, 'group', NULL, NULL, ?3, '', ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10)",
            params![
                "seed-bnode-grp-trilogy",
                map_id,
                "第一阶段：魔戒正传三部曲（推荐先看）",
                "#6366f1",
                40.0_f64,
                40.0_f64,
                880.0_f64,
                220.0_f64,
                now,
                now,
            ],
        )?;
        conn.execute(
            "INSERT INTO custom_board_map_nodes (
                id, map_id, node_type, item_id, parent_group_id, label, note_text,
                color, x, y, width, height, z_index, created_at, updated_at
            ) VALUES (?1, ?2, 'group', NULL, NULL, ?3, '', ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10)",
            params![
                "seed-bnode-grp-prequel",
                map_id,
                "第二阶段：前传扩展补完",
                "#f59e0b",
                40.0_f64,
                310.0_f64,
                560.0_f64,
                200.0_f64,
                now,
                now,
            ],
        )?;

        // Item nodes
        let item_nodes = [
            ("seed-bnode-lotr-1", "seed-bitem-lotr-1", "seed-bnode-grp-trilogy", "指环王：护戒使者", 24.0_f64, 64.0_f64),
            ("seed-bnode-lotr-2", "seed-bitem-lotr-2", "seed-bnode-grp-trilogy", "指环王：双塔奇兵", 314.0_f64, 64.0_f64),
            ("seed-bnode-lotr-3", "seed-bitem-lotr-3", "seed-bnode-grp-trilogy", "指环王：王者无敌", 604.0_f64, 64.0_f64),
            ("seed-bnode-hobbit-1", "seed-bitem-hobbit-1", "seed-bnode-grp-prequel", "霍比特人：意外之旅", 24.0_f64, 60.0_f64),
        ];
        for (nid, iid, gid, label, x, y) in item_nodes {
            conn.execute(
                "INSERT INTO custom_board_map_nodes (
                    id, map_id, node_type, item_id, parent_group_id, label, note_text,
                    color, x, y, width, height, z_index, created_at, updated_at
                ) VALUES (?1, ?2, 'item', ?3, ?4, ?5, '', NULL, ?6, ?7, 250.0, 120.0, 10, ?8, ?9)",
                params![nid, map_id, iid, gid, label, x, y, now, now],
            )?;
        }

        // Note node
        conn.execute(
            "INSERT INTO custom_board_map_nodes (
                id, map_id, node_type, item_id, parent_group_id, label, note_text,
                color, x, y, width, height, z_index, created_at, updated_at
            ) VALUES (?1, ?2, 'note', NULL, ?3, ?4, ?5, '#fef3c7', 300.0, 60.0, 230.0, 110.0, 10, ?6, ?7)",
            params![
                "seed-bnode-note-tip",
                map_id,
                "seed-bnode-grp-prequel",
                "观影顺序提示",
                "建议优先观看正传加长版三部曲建立完整世界观，再补前传《霍比特人》收获更多彩蛋呼应。",
                now,
                now,
            ],
        )?;

        // Typed edges
        let edges = [
            ("seed-bedge-1", "seed-bnode-lotr-1", "seed-bnode-lotr-2", "sequel", "续集", 0_i64),
            ("seed-bedge-2", "seed-bnode-lotr-2", "seed-bnode-lotr-3", "sequel", "终章续集", 0_i64),
            ("seed-bedge-3", "seed-bnode-lotr-3", "seed-bnode-hobbit-1", "order", "推荐补看顺序", 1_i64),
            ("seed-bedge-4", "seed-bnode-hobbit-1", "seed-bnode-lotr-1", "prequel", "故事时间线前传", 0_i64),
        ];
        for (eid, src, dst, etype, label, animated) in edges {
            conn.execute(
                "INSERT INTO custom_board_map_edges (
                    id, map_id, source_node_id, target_node_id, edge_type, label,
                    animated, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![eid, map_id, src, dst, etype, label, animated, now, now],
            )?;
        }

        conn.execute(
            "INSERT OR REPLACE INTO app_meta (key, value, updated_at) VALUES (?1, '1', ?2)",
            params![CUSTOM_BOARDS_SEED_FLAG_KEY, now],
        )?;
        Ok(())
    })();

    match tx_res {
        Ok(()) => {
            conn.execute_batch("RELEASE SAVEPOINT origicue_seed_boards_v7;")?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO SAVEPOINT origicue_seed_boards_v7; RELEASE SAVEPOINT origicue_seed_boards_v7;",
            );
            Err(err)
        }
    }
}
