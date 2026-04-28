use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, RwLock};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

// Mirrors the §5 default-settings table 1:1. Loaded once at startup from
// SQLite and cached in `AppState.settings` (RwLock) per §16 trap #5.
//
// `notifications_paused` (Phase 8) is the persisted equivalent of the tray
// "Pause Notifications" toggle — when true, the pipe handler short-circuits
// Message requests with a friendly response instead of showing the overlay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub theme: String,
    pub accent_color: String,
    pub bubble_bg: String,
    pub bubble_text: String,
    pub text_scale: f32,
    pub ui_scale: f32,
    /// Multiplier on top of `ui_scale` that affects only the sticker image
    /// (not the bubble or layout). Lets the user shrink the chibi sticker
    /// while keeping the bubble at "comfortable" reading size, or vice-versa.
    pub sticker_scale: f32,
    pub duration_ms: u32,
    pub position: Position,
    pub edge_offset_px: u32,
    pub start_minimized: bool,
    pub autostart: bool,
    pub default_sticker_id: Option<String>,
    pub sound_master_volume: f32,
    pub sound_enabled: bool,
    pub notifications_paused: bool,
}

pub struct AppState {
    pub settings: RwLock<Settings>,
    // Mutex per §16 trap #2: don't share rusqlite::Connection across threads.
    // Lock briefly (a few ms per query); never hold across an await.
    pub db: Mutex<Connection>,
}
