//! OrigiCue Desktop (Tauri v2) library entrypoint.
//! Owned by `architect`. Declares all modules, initializes sanitized tracing, AppState,
//! SQLite versioned schema, Windows tray icon, global shortcut (`Ctrl+Shift+O`), three-window
//! lifecycle (`main` / `quick` / `dropzone`), signed in-app updater, custom boards & series maps,
//! and registers all 103 IPC commands.

pub mod commands;
pub mod db;
pub mod error;
pub mod linkmeta;
pub mod media;
pub mod models;
pub mod prompts;
pub mod providers;
pub mod secrets;
pub mod state;
pub mod storage;
pub mod updater;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::error::sanitize_sensitive_text;
use crate::models::{
    QuickOpenEvent, QuickOpenSource, QuickWindowMode, SettingsChangedEvent,
    DEFAULT_GLOBAL_SHORTCUT, EVENT_QUICK_OPEN, EVENT_SETTINGS_CHANGED,
};
use crate::state::AppState;

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("origicue_desktop_lib=info,warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

/// Shows and focuses the `main` window from tray or command.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Shows and focuses the dual-mode `quick` floating window (`capture` or `reverse`)
/// and emits `origicue://quick-open` with an up-to-date clipboard hint.
pub fn open_quick_window(app: &AppHandle, source: QuickOpenSource, mode: QuickWindowMode) {
    if let Some(window) = app.get_webview_window("quick") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let clipboard_hint = commands::desktop::inspect_clipboard_best_effort(app);
    let payload = QuickOpenEvent {
        source,
        mode,
        clipboard_hint: Some(clipboard_hint),
    };
    let _ = app.emit(EVENT_QUICK_OPEN, payload);
}

/// Lazily creates and shows the floating `dropzone` window when enabled, or destroys it when
/// disabled so an unused dropzone consumes zero WebView2 idle memory.
pub fn set_dropzone_window_visible(app: &AppHandle, visible: bool) -> bool {
    if visible {
        if let Some(window) = app.get_webview_window("dropzone") {
            let _ = window.unminimize();
            let _ = window.show();
            return window.is_visible().unwrap_or(true);
        }

        match WebviewWindowBuilder::new(
            app,
            "dropzone",
            WebviewUrl::App("index.html#/dropzone".into()),
        )
        .title("OrigiCue 悬浮投递窗")
        .inner_size(160.0, 160.0)
        .min_inner_size(140.0, 140.0)
        .always_on_top(true)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .visible(true)
        .build()
        {
            Ok(window) => window.is_visible().unwrap_or(true),
            Err(err) => {
                tracing::warn!(
                    "Failed to lazily create dropzone window: {}",
                    sanitize_sensitive_text(&err.to_string())
                );
                false
            }
        }
    } else {
        if let Some(window) = app.get_webview_window("dropzone") {
            let _ = window.destroy();
        }
        false
    }
}

/// Toggles the floating `dropzone` window visibility from the system tray,
/// persists `dropzone_enabled` in settings, and broadcasts `origicue://settings-changed`.
pub fn toggle_dropzone_window(app: &AppHandle) -> bool {
    let currently_visible = app
        .get_webview_window("dropzone")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    let next_visible = set_dropzone_window_visible(app, !currently_visible);

    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut settings) = state.with_db(db::get_app_settings) {
            settings.dropzone_enabled = next_visible;
            if let Ok(saved) = state.with_db(|conn| db::save_app_settings(conn, &settings)) {
                let _ = app.emit(
                    EVENT_SETTINGS_CHANGED,
                    SettingsChangedEvent {
                        theme: saved.theme,
                        global_shortcut: saved.global_shortcut,
                        minimize_to_tray_on_close: saved.minimize_to_tray_on_close,
                        dropzone_enabled: saved.dropzone_enabled,
                        ui_mode: saved.ui_mode,
                    },
                );
            }
        }
    }

    next_visible
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_main = MenuItem::with_id(app, "show_main", "打开 OrigiCue 主窗口", true, None::<&str>)?;
    let show_quick_capture = MenuItem::with_id(
        app,
        "show_quick_capture",
        format!("速记收集 ({DEFAULT_GLOBAL_SHORTCUT})"),
        true,
        None::<&str>,
    )?;
    if let Some(state) = app.try_state::<AppState>() {
        state.set_tray_quick_capture_item(show_quick_capture.clone());
    }
    let show_quick_reverse =
        MenuItem::with_id(app, "show_quick_reverse", "快速反推", true, None::<&str>)?;
    let toggle_dropzone = MenuItem::with_id(
        app,
        "toggle_dropzone",
        "显示/隐藏悬浮投递窗",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出 OrigiCue", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_main,
            &show_quick_capture,
            &show_quick_reverse,
            &toggle_dropzone,
            &separator,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("origicue-tray")
        .menu(&menu)
        .tooltip("OrigiCue 溯词 - 个人灵感与知识库")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show_main" => show_main_window(app),
            "show_quick_capture" => {
                open_quick_window(app, QuickOpenSource::Tray, QuickWindowMode::Capture)
            }
            "show_quick_reverse" => {
                open_quick_window(app, QuickOpenSource::Tray, QuickWindowMode::Reverse)
            }
            "toggle_dropzone" => {
                let _ = toggle_dropzone_window(app);
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.mark_quitting();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

/// Registers (or re-registers) the global quick-open shortcut without panicking on OS conflicts.
pub fn register_quick_shortcut(app: &AppHandle, shortcut: &str) {
    let trimmed = shortcut.trim();
    if trimmed.is_empty() {
        return;
    }

    if let Some(state) = app.try_state::<AppState>() {
        if let Some(previous) = state.active_shortcut() {
            if previous != trimmed {
                let _ = app.global_shortcut().unregister(previous.as_str());
            }
        }
    }

    match app.global_shortcut().register(trimmed) {
        Ok(()) => {
            if let Some(state) = app.try_state::<AppState>() {
                state.set_active_shortcut(Some(trimmed.to_string()));
                state.update_tray_shortcut_label(trimmed);
            }
            tracing::info!("Registered global shortcut: {trimmed}");
        }
        Err(err) => {
            tracing::warn!(
                "Failed to register global shortcut '{trimmed}': {}",
                sanitize_sensitive_text(&err.to_string())
            );
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        open_quick_window(app, QuickOpenSource::Shortcut, QuickWindowMode::Capture);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let app_handle = app.handle();
            let data_dir = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("com.origicue.desktop"));

            let state = AppState::new(data_dir).inspect_err(|err| {
                tracing::error!("Failed to initialize AppState: {}", err.message);
            })?;

            // Initialize SQLite schema (including v1->v2 knowledge base + FTS5 migrations)
            if let Err(err) = state.with_db(db::init_database) {
                tracing::error!(
                    "Database initialization warning: {}",
                    sanitize_sensitive_text(&err.to_string())
                );
            }

            // Load persisted tray, shortcut, and dropzone preferences
            let mut shortcut_to_register = DEFAULT_GLOBAL_SHORTCUT.to_string();
            let mut show_dropzone_on_start = false;
            if let Ok(settings) = state.with_db(db::get_app_settings) {
                state.set_minimize_to_tray(settings.minimize_to_tray_on_close);
                show_dropzone_on_start = settings.dropzone_enabled;
                if !settings.global_shortcut.trim().is_empty() {
                    shortcut_to_register = settings.global_shortcut;
                }
                let ffmpeg = media::probe_ffmpeg_status(settings.ffmpeg_custom_path.as_deref(), false);
                state.set_cached_ffmpeg_status(ffmpeg);
            }

            app.manage(state);

            if let Err(err) = setup_tray(app_handle) {
                tracing::warn!(
                    "Tray setup warning: {}",
                    sanitize_sensitive_text(&err.to_string())
                );
            }

            register_quick_shortcut(app_handle, &shortcut_to_register);

            if show_dropzone_on_start {
                let _ = set_dropzone_window_visible(app_handle, true);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                if state.is_quitting() {
                    return;
                }
                match window.label() {
                    "quick" | "dropzone" => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    "main" if state.should_minimize_to_tray() => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Desktop & System (`rust-core`)
            commands::desktop::get_app_info,
            commands::desktop::show_window,
            commands::desktop::hide_window,
            commands::desktop::open_data_dir,
            commands::desktop::reveal_media_in_explorer,
            commands::desktop::check_clipboard_media,
            commands::desktop::open_external_url,
            commands::desktop::set_dropzone_visible,
            commands::desktop::get_dropzone_visible,
            // Settings & Providers Config (`rust-core`)
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::list_providers,
            commands::settings::upsert_provider,
            commands::settings::delete_provider,
            commands::settings::set_provider_api_key,
            commands::settings::clear_provider_api_key,
            // Projects (`rust-core`)
            commands::projects::list_projects,
            commands::projects::get_project,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::projects::export_project,
            // Prompts & Versions (`rust-core`)
            commands::prompts::list_prompts,
            commands::prompts::get_prompt,
            commands::prompts::create_prompt,
            commands::prompts::update_prompt,
            commands::prompts::delete_prompt,
            commands::prompts::create_prompt_version,
            commands::prompts::rollback_prompt_version,
            commands::prompts::save_reverse_to_project,
            // Media & FFmpeg (`rust-media`)
            commands::media::probe_ffmpeg,
            commands::media::import_media_file,
            commands::media::import_media_from_clipboard,
            commands::media::preprocess_video,
            commands::media::inspect_media,
            // Reverse Execution & Clipboard Bridge (`rust-providers`)
            commands::reverse::test_provider_connection,
            commands::reverse::list_provider_models,
            commands::reverse::run_reverse_analysis,
            commands::reverse::refine_reverse_analysis,
            commands::reverse::cancel_reverse_analysis,
            commands::reverse::prepare_clipboard_bridge_package,
            commands::reverse::parse_clipboard_bridge_response,
            // Personal Knowledge Base / Inspiration Box (`rust-core`)
            commands::knowledge::list_knowledge_items,
            commands::knowledge::get_knowledge_item,
            commands::knowledge::create_knowledge_item,
            commands::knowledge::update_knowledge_item,
            commands::knowledge::delete_knowledge_item,
            commands::knowledge::batch_update_knowledge_items,
            commands::knowledge::list_knowledge_categories,
            commands::knowledge::upsert_knowledge_category,
            commands::knowledge::reorder_knowledge_categories,
            commands::knowledge::delete_knowledge_category,
            commands::knowledge::list_knowledge_tags,
            commands::knowledge::rename_knowledge_tag,
            commands::knowledge::merge_knowledge_tags,
            commands::knowledge::delete_knowledge_tag,
            commands::knowledge::save_reverse_to_knowledge,
            commands::knowledge::save_knowledge_to_project,
            commands::knowledge::export_knowledge,
            // Link Metadata & Manual AI Knowledge Organize (`rust-providers`)
            commands::organize::fetch_link_metadata,
            commands::organize::organize_knowledge_item,
            commands::organize::batch_organize_knowledge,
            commands::organize::cancel_knowledge_organize,
            commands::organize::undo_knowledge_organize,
            commands::organize::prepare_clipboard_organize_package,
            commands::organize::parse_clipboard_organize_response,
            // In-App Updater (`rust-providers`)
            commands::updater::check_for_updates,
            commands::updater::prepare_offline_update_package,
            commands::updater::download_update,
            commands::updater::install_downloaded_update,
            commands::updater::cancel_update_download,
            commands::updater::skip_update_version,
            // Custom Boards & Series Maps (`rust-core`)
            commands::boards::list_board_templates,
            commands::boards::list_boards,
            commands::boards::get_board,
            commands::boards::create_board,
            commands::boards::update_board,
            commands::boards::delete_board,
            commands::boards::export_board,
            commands::boards::list_board_items,
            commands::boards::get_board_item,
            commands::boards::create_board_item,
            commands::boards::update_board_item,
            commands::boards::delete_board_item,
            commands::boards::patch_board_item_field,
            commands::boards::link_board_item_knowledge,
            commands::boards::list_board_maps,
            commands::boards::get_board_map,
            commands::boards::create_board_map,
            commands::boards::update_board_map,
            commands::boards::delete_board_map,
            commands::boards::upsert_board_map_node,
            commands::boards::delete_board_map_node,
            commands::boards::batch_update_board_map_layout,
            commands::boards::upsert_board_map_edge,
            commands::boards::delete_board_map_edge,
            commands::boards::save_board_map_png,
            // Custom Boards AI Generation (`rust-providers`)
            commands::board_ai::ai_generate_board_schema,
            commands::board_ai::ai_generate_board_map,
            commands::board_ai::cancel_board_ai_generation,
            commands::board_ai::prepare_clipboard_board_ai_package,
            commands::board_ai::parse_clipboard_board_ai_response,
            commands::board_ai::apply_generated_board_map,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OrigiCue Desktop application");
}
