use crate::audio;
use crate::sounds;
use crate::state::{AppState, Position};
use crate::stickers::{self, Resolved};
use serde::Serialize;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Listener, Manager, PhysicalPosition};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

const OVERLAY_LABEL: &str = "overlay";
const PLACEHOLDER_URL: &str = "/silvia-placeholder.png";

// Window dimensions match tauri.conf.json. Kept as constants here so the
// position math doesn't round-trip through Tauri's Window API.
const WIN_W: i32 = 420;
const WIN_H: i32 = 240;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPayload {
    pub text: Option<String>,
    /// Either a SvelteKit-served URL (starts with `/`) for the placeholder, or
    /// an absolute Windows path that the frontend will pass through `convertFileSrc`.
    pub sticker_url: String,
    pub duration_ms: u32,
    pub position: Position,
    pub theme_vars: ThemeVars,
    pub text_scale: f32,
    pub ui_scale: f32,
    pub sticker_scale: f32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ThemeVars {
    pub bubble_bg: String,
    pub bubble_text: String,
    pub accent: String,
}

/// Result of attempting to show the overlay. The pipe handler discriminates
/// these so the agent gets a structured "paused" response rather than a
/// generic error.
pub enum ShowResult {
    Shown,
    Paused,
}

/// Primary monitor's work area in physical pixels — i.e. screen rect with the
/// taskbar excluded. `Tauri::Monitor::size()` doesn't expose this; Win32
/// `SystemParametersInfo(SPI_GETWORKAREA)` is the canonical source.
fn primary_work_area() -> Result<RECT, String> {
    let mut rect = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .map_err(|e| format!("SystemParametersInfo(SPI_GETWORKAREA): {e}"))?;
    }
    Ok(rect)
}

pub async fn show_overlay(
    app: &AppHandle,
    text: Option<String>,
    sticker_arg: Option<String>,
    sound_arg: Option<String>,
) -> Result<ShowResult, Box<dyn std::error::Error + Send + Sync>> {
    // Snapshot the settings atomically. `notifications_paused` is checked
    // here instead of in the pipe handler so a race between toggling the
    // tray and a Message request resolves consistently.
    let (
        bubble_bg,
        bubble_text,
        accent,
        text_scale,
        ui_scale,
        sticker_scale,
        duration_ms,
        position,
        edge_offset_px,
        default_sticker_id,
        sound_enabled,
        sound_master_volume,
        notifications_paused,
    ) = {
        let state = app.state::<AppState>();
        let s = state.settings.read().expect("settings rwlock poisoned");
        (
            s.bubble_bg.clone(),
            s.bubble_text.clone(),
            s.accent_color.clone(),
            s.text_scale,
            s.ui_scale,
            s.sticker_scale,
            s.duration_ms,
            s.position,
            s.edge_offset_px as i32,
            s.default_sticker_id.clone(),
            s.sound_enabled,
            s.sound_master_volume,
            s.notifications_paused,
        )
    };

    if notifications_paused {
        log::info!("show_overlay short-circuited: notifications paused");
        return Ok(ShowResult::Paused);
    }

    // Resolve the sticker AND look up its attached sound + the override sound
    // under one db lock. Mutex held briefly, no awaits inside.
    let (resolved, sticker_sound, override_sound) = {
        let state = app.state::<AppState>();
        let conn = state.db.lock().expect("db mutex poisoned");
        let resolved =
            stickers::resolve(&conn, sticker_arg.as_deref(), default_sticker_id.as_deref())?;

        let sticker_sound = if sound_enabled {
            if let Resolved::Found(ref s) = resolved {
                if let Some(sid) = &s.sound_id {
                    sounds::find_by_id(&conn, sid)
                        .ok()
                        .flatten()
                        .map(|snd| (PathBuf::from(snd.file_path), snd.volume))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        // Agent-supplied `sound` override: looked up by name in the library.
        // If it doesn't exist we surface a clear error rather than silently
        // dropping it, so the agent learns the name was wrong.
        let override_sound = if sound_enabled {
            if let Some(name) = sound_arg.as_deref() {
                match sounds::find_by_name(&conn, name)? {
                    Some(snd) => Some((PathBuf::from(snd.file_path), snd.volume)),
                    None => {
                        return Err(format!("Sound '{name}' not found in library").into());
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        (resolved, sticker_sound, override_sound)
    };

    let sticker_url = match resolved {
        Resolved::Found(s) => s.file_path,
        Resolved::NoDefault => PLACEHOLDER_URL.to_string(),
        Resolved::NotFound(name) => {
            return Err(format!("Sticker '{name}' not found").into());
        }
    };

    let payload = OverlayPayload {
        text: text.filter(|t| !t.trim().is_empty()),
        sticker_url,
        duration_ms,
        position,
        theme_vars: ThemeVars {
            bubble_bg,
            bubble_text,
            accent,
        },
        text_scale,
        ui_scale,
        sticker_scale,
    };

    let window = app
        .get_webview_window(OVERLAY_LABEL)
        .ok_or("overlay window not found")?;

    // Position relative to the work area (excludes taskbar) so the overlay
    // doesn't overlap with the taskbar at bottom positions.
    let work = primary_work_area()?;
    let wx = work.left;
    let wy = work.top;
    let ww = work.right - work.left;
    let wh = work.bottom - work.top;

    let (x, y) = match payload.position {
        Position::TopLeft => (wx + edge_offset_px, wy + edge_offset_px),
        Position::TopRight => (wx + ww - WIN_W - edge_offset_px, wy + edge_offset_px),
        Position::BottomLeft => (wx + edge_offset_px, wy + wh - WIN_H - edge_offset_px),
        Position::BottomRight => (
            wx + ww - WIN_W - edge_offset_px,
            wy + wh - WIN_H - edge_offset_px,
        ),
    };

    window.set_position(PhysicalPosition::new(x, y))?;
    window.show()?;

    // §16 trap #3: window.show() → small RAF tick → emit("show-overlay").
    tokio::time::sleep(Duration::from_millis(16)).await;

    app.emit_to(OVERLAY_LABEL, "show-overlay", payload)?;

    // §6.4: fire-and-forget audio. The new sound-library model lets sticker
    // sound and agent-requested sound layer simultaneously — each `audio::play`
    // owns its own thread + OutputStream, so two concurrent plays mix cleanly.
    if let Some((path, sticker_vol)) = sticker_sound {
        audio::play(&path, sticker_vol * sound_master_volume);
    }
    if let Some((path, sound_vol)) = override_sound {
        audio::play(&path, sound_vol * sound_master_volume);
    }

    Ok(ShowResult::Shown)
}

pub fn register_overlay_listeners(app: &AppHandle) {
    let app_handle = app.clone();
    app.listen("overlay-finished", move |_event| {
        if let Some(window) = app_handle.get_webview_window(OVERLAY_LABEL) {
            let _ = window.hide();
        }
    });
}
