use crate::audio;
use crate::db;
use crate::sounds::{self, Sound};
use crate::state::{AppState, Settings};
use crate::stickers::{self, Sticker};
use rusqlite::params;
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

// ---- Stickers ---------------------------------------------------------

#[tauri::command]
pub fn list_stickers(state: State<'_, AppState>) -> Result<Vec<Sticker>, String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::list(&conn).map_err(|e| format!("list stickers: {e}"))
}

#[tauri::command]
pub fn add_sticker(
    state: State<'_, AppState>,
    source_path: String,
    description: Option<String>,
) -> Result<Sticker, String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::add(&conn, &PathBuf::from(source_path), description.as_deref())
        .map_err(|e| format!("add sticker: {e}"))
}

#[tauri::command]
pub fn update_sticker_description(
    state: State<'_, AppState>,
    id: String,
    description: Option<String>,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::update_description(&conn, &id, description.as_deref())
        .map_err(|e| format!("update description: {e}"))
}

#[tauri::command]
pub fn rename_sticker(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("sticker name cannot be empty".into());
    }
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::rename(&conn, &id, trimmed).map_err(|e| format!("rename sticker: {e}"))
}

#[tauri::command]
pub fn delete_sticker(state: State<'_, AppState>, id: String) -> Result<(), String> {
    {
        let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
        stickers::delete(&conn, &id).map_err(|e| format!("delete sticker: {e}"))?;
    }
    // Keep the in-memory settings cache in sync if the deleted sticker was the default.
    let mut s = state
        .settings
        .write()
        .map_err(|e| format!("settings rwlock: {e}"))?;
    if s.default_sticker_id.as_deref() == Some(&id) {
        s.default_sticker_id = None;
    }
    Ok(())
}

#[tauri::command]
pub fn set_default_sticker(state: State<'_, AppState>, id: String) -> Result<(), String> {
    {
        let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
        stickers::set_default(&conn, &id).map_err(|e| format!("set default: {e}"))?;
    }
    let mut s = state
        .settings
        .write()
        .map_err(|e| format!("settings rwlock: {e}"))?;
    s.default_sticker_id = Some(id);
    Ok(())
}

#[tauri::command]
pub fn reorder_stickers(state: State<'_, AppState>, ids: Vec<String>) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::reorder(&conn, &ids).map_err(|e| format!("reorder: {e}"))
}

#[tauri::command]
pub fn attach_library_sound(
    state: State<'_, AppState>,
    sticker_id: String,
    sound_id: String,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::attach_library_sound(&conn, &sticker_id, &sound_id)
        .map_err(|e| format!("attach library sound: {e}"))
}

#[tauri::command]
pub fn detach_sound(state: State<'_, AppState>, sticker_id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    stickers::detach_sound(&conn, &sticker_id).map_err(|e| format!("detach sound: {e}"))
}

// ---- Sound Library (Phase 10) -----------------------------------------

#[tauri::command]
pub fn list_library_sounds(state: State<'_, AppState>) -> Result<Vec<Sound>, String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::list(&conn).map_err(|e| format!("list sounds: {e}"))
}

#[tauri::command]
pub fn add_library_sound(
    state: State<'_, AppState>,
    source_path: String,
    description: Option<String>,
    volume: Option<f32>,
) -> Result<Sound, String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::add(
        &conn,
        &PathBuf::from(source_path),
        description.as_deref(),
        volume.unwrap_or(0.7),
    )
    .map_err(|e| format!("add sound: {e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchAddResult {
    pub added: Vec<Sound>,
    pub errors: Vec<String>,
}

#[tauri::command]
pub fn add_library_sounds_batch(
    state: State<'_, AppState>,
    source_paths: Vec<String>,
    volume: Option<f32>,
) -> Result<BatchAddResult, String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    let paths: Vec<PathBuf> = source_paths.into_iter().map(PathBuf::from).collect();
    let (added, errors) = sounds::add_many(&conn, &paths, volume.unwrap_or(0.7));
    Ok(BatchAddResult { added, errors })
}

#[tauri::command]
pub fn rename_library_sound(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("sound name cannot be empty".into());
    }
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::rename(&conn, &id, trimmed).map_err(|e| format!("rename: {e}"))
}

#[tauri::command]
pub fn update_library_sound_description(
    state: State<'_, AppState>,
    id: String,
    description: Option<String>,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::update_description(&conn, &id, description.as_deref())
        .map_err(|e| format!("update sound description: {e}"))
}

#[tauri::command]
pub fn update_library_sound_volume(
    state: State<'_, AppState>,
    id: String,
    volume: f32,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::update_volume(&conn, &id, volume).map_err(|e| format!("update sound volume: {e}"))
}

#[tauri::command]
pub fn delete_library_sound(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    sounds::delete(&conn, &id).map_err(|e| format!("delete sound: {e}"))
}

#[tauri::command]
pub fn preview_library_sound(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let (path, vol, master_vol, sound_enabled) = {
        let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
        let snd = sounds::find_by_id(&conn, &id)
            .map_err(|e| format!("find sound: {e}"))?
            .ok_or("sound not found")?;
        let s = state
            .settings
            .read()
            .map_err(|e| format!("settings rwlock: {e}"))?;
        (
            PathBuf::from(snd.file_path),
            snd.volume,
            s.sound_master_volume,
            s.sound_enabled,
        )
    };
    if !sound_enabled {
        return Err("sounds are disabled in settings".into());
    }
    audio::play(&path, vol * master_vol);
    Ok(())
}

// ---- Settings ---------------------------------------------------------

// Whitelist of known setting keys — `update_setting` rejects anything else so
// the frontend can't introduce arbitrary key/value pairs into the DB.
const KNOWN_SETTING_KEYS: &[&str] = &[
    "theme",
    "accent_color",
    "bubble_bg",
    "bubble_text",
    "text_scale",
    "ui_scale",
    "sticker_scale",
    "duration_ms",
    "position",
    "edge_offset_px",
    "start_minimized",
    "autostart",
    "default_sticker_id",
    "sound_master_volume",
    "sound_enabled",
    "notifications_paused",
];

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let s = state
        .settings
        .read()
        .map_err(|e| format!("settings rwlock: {e}"))?;
    Ok(s.clone())
}

#[tauri::command]
pub async fn preview_overlay(app: tauri::AppHandle) -> Result<(), String> {
    crate::overlay::show_overlay(
        &app,
        Some("おかえりなさい — preview message from Silvia.".to_string()),
        None,
        None,
    )
    .await
    .map(|_| ())
    .map_err(|e| format!("preview: {e}"))
}

#[tauri::command]
pub fn toggle_notifications_paused(state: State<'_, AppState>) -> Result<bool, String> {
    let new_value = {
        let mut s = state
            .settings
            .write()
            .map_err(|e| format!("settings rwlock: {e}"))?;
        s.notifications_paused = !s.notifications_paused;
        s.notifications_paused
    };
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    conn.execute(
        "UPDATE settings SET value = ?1 WHERE key = 'notifications_paused'",
        params![serde_json::Value::Bool(new_value).to_string()],
    )
    .map_err(|e| format!("persist toggle: {e}"))?;
    Ok(new_value)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpStatus {
    pub pipe_listening: bool,
    pub node_version: Option<String>,
    pub bridge_path: Option<String>,
    pub claude_config_path: String,
}

#[tauri::command]
pub fn get_mcp_status(app: tauri::AppHandle) -> McpStatus {
    McpStatus {
        pipe_listening: true,
        node_version: detect_node(),
        bridge_path: find_bridge_path(&app),
        claude_config_path: claude_config_path(),
    }
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let win_path = path.replace('/', "\\");
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", win_path))
        .spawn()
        .map_err(|e| format!("explorer: {e}"))?;
    Ok(())
}

fn detect_node() -> Option<String> {
    let output = std::process::Command::new("node")
        .arg("--version")
        .output()
        .ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        None
    }
}

fn find_bridge_path(app: &tauri::AppHandle) -> Option<String> {
    use tauri::Manager;

    // 1. Bundled resource (production install via NSIS): ships next to the
    //    exe under <install_dir>/resources/mcp-bridge/index.js. This is the
    //    canonical path post-Phase-12.
    if let Ok(resource_dir) = app.path().resource_dir() {
        let bundled = resource_dir.join("mcp-bridge").join("index.js");
        if bundled.exists() {
            return Some(bundled.to_string_lossy().replace('\\', "/"));
        }
    }

    // 2. Legacy/manual install: %APPDATA%\silvia-com-mcp\bridge\index.js.
    //    Power users who hand-drop the bundled file there can still wire up.
    let app_data = db::app_data_dir().join("bridge").join("index.js");
    if app_data.exists() {
        return Some(app_data.to_string_lossy().replace('\\', "/"));
    }

    // 3. Dev: walk up from the running exe to find <repo>/mcp-bridge/dist/index.js.
    //    Tries several depths to handle the cargo target layout regardless of profile.
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(6) {
            let candidate = ancestor.join("mcp-bridge").join("dist").join("index.js");
            if candidate.exists() {
                return Some(candidate.to_string_lossy().replace('\\', "/"));
            }
        }
    }

    None
}

fn claude_config_path() -> String {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    PathBuf::from(appdata)
        .join("Claude")
        .join("claude_desktop_config.json")
        .to_string_lossy()
        .replace('\\', "/")
}

#[tauri::command]
pub fn update_setting(
    state: State<'_, AppState>,
    key: String,
    value: serde_json::Value,
) -> Result<(), String> {
    if !KNOWN_SETTING_KEYS.contains(&key.as_str()) {
        return Err(format!("unknown setting key: {key}"));
    }

    let value_json = value.to_string();

    {
        let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
        conn.execute(
            "UPDATE settings SET value = ?1 WHERE key = ?2",
            params![value_json, key],
        )
        .map_err(|e| format!("update settings: {e}"))?;
    }

    // Reload the cache so subsequent overlays / readers see the new value.
    let new_settings = {
        let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
        db::load_settings(&conn).map_err(|e| format!("reload settings: {e}"))?
    };

    let mut s = state
        .settings
        .write()
        .map_err(|e| format!("settings rwlock: {e}"))?;
    *s = new_settings;
    Ok(())
}
