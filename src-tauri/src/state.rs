//! Global managed Tauri `AppState` (SQLite connection, local directories, cancellation tokens,
//! cached FFmpeg status, and window/tray lifecycle flags).
//! Owned by `architect`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use rusqlite::Connection;
use tokio::sync::Notify;

use crate::error::{AppError, AppResult};
use crate::models::FfmpegStatus;

/// Lightweight cooperative cancellation token usable from both sync and async code.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        self.notify.notified().await;
    }
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub media_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    db: Mutex<Connection>,
    active_cancellations: Mutex<HashMap<String, CancelToken>>,
    ffmpeg_status: RwLock<Option<FfmpegStatus>>,
    minimize_to_tray: AtomicBool,
    active_shortcut: RwLock<Option<String>>,
    quitting: AtomicBool,
    tray_quick_capture_item: Mutex<Option<tauri::menu::MenuItem<tauri::Wry>>>,
    pub updater_session: Arc<tokio::sync::Mutex<Option<crate::updater::ActiveUpdaterSession>>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        let media_dir = data_dir.join("media");
        let cache_dir = data_dir.join("cache");
        let logs_dir = data_dir.join("logs");

        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&media_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&logs_dir)?;

        let db_path = data_dir.join("origicue.db");
        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;

        Ok(Self {
            data_dir,
            db_path,
            media_dir,
            cache_dir,
            logs_dir,
            db: Mutex::new(conn),
            active_cancellations: Mutex::new(HashMap::new()),
            ffmpeg_status: RwLock::new(None),
            minimize_to_tray: AtomicBool::new(true),
            active_shortcut: RwLock::new(None),
            quitting: AtomicBool::new(false),
            tray_quick_capture_item: Mutex::new(None),
            updater_session: Arc::new(tokio::sync::Mutex::new(None)),
        })
    }

    /// Executes a closure with exclusive access to the SQLite connection.
    pub fn with_db<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let conn = self
            .db
            .lock()
            .map_err(|_| AppError::db("SQLite 连接锁异常，请重启应用重试。"))?;
        f(&conn)
    }

    /// Executes a closure with mutable access to the SQLite connection (for transactions).
    pub fn with_db_mut<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut Connection) -> AppResult<T>,
    {
        let mut conn = self
            .db
            .lock()
            .map_err(|_| AppError::db("SQLite 连接锁异常，请重启应用重试。"))?;
        f(&mut conn)
    }

    /// Registers a cancellation token for a reverse/media request ID.
    pub fn register_cancellation(&self, request_id: &str) -> CancelToken {
        let token = CancelToken::new();
        if let Ok(mut map) = self.active_cancellations.lock() {
            map.insert(request_id.to_string(), token.clone());
        }
        token
    }

    /// Signals cancellation for a given request ID. Returns `true` if the task existed.
    pub fn cancel_request(&self, request_id: &str) -> bool {
        if let Ok(map) = self.active_cancellations.lock() {
            if let Some(token) = map.get(request_id) {
                token.cancel();
                return true;
            }
        }
        false
    }

    /// Removes a completed or cancelled request token from tracking.
    pub fn remove_cancellation(&self, request_id: &str) {
        if let Ok(mut map) = self.active_cancellations.lock() {
            map.remove(request_id);
        }
    }

    pub fn cached_ffmpeg_status(&self) -> Option<FfmpegStatus> {
        self.ffmpeg_status.read().ok().and_then(|guard| guard.clone())
    }

    pub fn set_cached_ffmpeg_status(&self, status: FfmpegStatus) {
        if let Ok(mut guard) = self.ffmpeg_status.write() {
            *guard = Some(status);
        }
    }

    pub fn should_minimize_to_tray(&self) -> bool {
        self.minimize_to_tray.load(Ordering::SeqCst)
    }

    pub fn set_minimize_to_tray(&self, enabled: bool) {
        self.minimize_to_tray.store(enabled, Ordering::SeqCst);
    }

    pub fn active_shortcut(&self) -> Option<String> {
        self.active_shortcut.read().ok().and_then(|g| g.clone())
    }

    pub fn set_active_shortcut(&self, shortcut: Option<String>) {
        if let Ok(mut g) = self.active_shortcut.write() {
            *g = shortcut;
        }
    }

    pub fn is_quitting(&self) -> bool {
        self.quitting.load(Ordering::SeqCst)
    }

    pub fn mark_quitting(&self) {
        self.quitting.store(true, Ordering::SeqCst);
    }

    pub fn reset_quitting(&self) {
        self.quitting.store(false, Ordering::SeqCst);
    }

    /// Stores the tray quick-capture menu item handle so its shortcut label stays in sync.
    pub fn set_tray_quick_capture_item(&self, item: tauri::menu::MenuItem<tauri::Wry>) {
        if let Ok(mut guard) = self.tray_quick_capture_item.lock() {
            *guard = Some(item);
        }
    }

    /// Updates the tray quick-capture menu item text when the global shortcut changes.
    pub fn update_tray_shortcut_label(&self, shortcut: &str) {
        if let Ok(guard) = self.tray_quick_capture_item.lock() {
            if let Some(ref item) = *guard {
                let _ = item.set_text(format!("速记收集 ({shortcut})"));
            }
        }
    }
}
