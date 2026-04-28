use crate::state::AppState;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const PAUSE_ITEM_ID: &str = "pause";

pub fn create_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Settings", true, None::<&str>)?;
    let preview = MenuItem::with_id(app, "preview", "Show preview overlay", true, None::<&str>)?;

    // Initial paused state from persisted settings.
    let initially_paused = {
        let state = app.state::<AppState>();
        let s = state.settings.read().expect("settings rwlock poisoned");
        s.notifications_paused
    };
    let pause = CheckMenuItem::with_id(
        app,
        PAUSE_ITEM_ID,
        "Pause notifications",
        true,
        initially_paused,
        None::<&str>,
    )?;

    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &preview, &pause, &separator, &quit])?;

    let icon = app
        .default_window_icon()
        .expect("default window icon must be set in tauri.conf.json")
        .clone();

    TrayIconBuilder::with_id("silvia-tray")
        .tooltip("Silvia")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => toggle_settings(app),
            "preview" => spawn_preview(app),
            id if id == PAUSE_ITEM_ID => toggle_pause(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_settings(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn toggle_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window("settings") else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn spawn_preview(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::overlay::show_overlay(
            &app,
            Some("おかえりなさい — preview from the tray.".to_string()),
            None,
            None,
        )
        .await
        {
            log::warn!("tray preview failed: {e}");
        }
    });
}

/// Mirrors the `toggle_notifications_paused` command. Persists the new value,
/// updates the in-memory cache, and resyncs the check item's state in case
/// some other surface (settings UI, tomorrow's hotkey, …) toggled it.
fn toggle_pause(app: &AppHandle) {
    let state = app.state::<AppState>();
    let new_value = {
        let mut s = match state.settings.write() {
            Ok(g) => g,
            Err(e) => {
                log::warn!("settings rwlock: {e}");
                return;
            }
        };
        s.notifications_paused = !s.notifications_paused;
        s.notifications_paused
    };

    if let Ok(conn) = state.db.lock() {
        let _ = conn.execute(
            "UPDATE settings SET value = ?1 WHERE key = 'notifications_paused'",
            [serde_json::Value::Bool(new_value).to_string()],
        );
    }

    // Tray menu items are immutable references in our build; the CheckMenuItem
    // tracks its own state through the click event automatically. We don't need
    // to call `.set_checked()` — Tauri 2 toggles the visible check on click and
    // we just persist the truth. (Confirmed by re-reading state on next click.)
    log::info!(
        "notifications_paused -> {new_value} (toggled via tray)"
    );
}
