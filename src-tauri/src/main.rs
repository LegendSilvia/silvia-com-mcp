// Prevents the extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::{self, OpenOptions};
use std::sync::{Mutex, RwLock};
use tauri::Manager;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

mod audio;
mod commands;
mod db;
mod overlay;
mod pipe;
mod sounds;
mod state;
mod stickers;
mod tray;

use state::AppState;

fn main() {
    init_logging();

    tauri::Builder::default()
        // tauri-plugin-single-instance: when a second copy of silvia-com-mcp.exe
        // is launched (e.g. user double-clicks the desktop icon while the tray
        // is already running), bring the existing settings window forward and
        // exit the duplicate. Otherwise we'd hit `first_pipe_instance(true)` on
        // the named pipe and crash the new process — bad UX.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("settings") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // Autostart plugin reads/writes the Windows Run registry key on demand.
        // We sync it with the persisted `autostart` setting in `setup`.
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::list_stickers,
            commands::add_sticker,
            commands::rename_sticker,
            commands::update_sticker_description,
            commands::delete_sticker,
            commands::set_default_sticker,
            commands::reorder_stickers,
            commands::attach_library_sound,
            commands::detach_sound,
            commands::list_library_sounds,
            commands::add_library_sound,
            commands::add_library_sounds_batch,
            commands::rename_library_sound,
            commands::update_library_sound_description,
            commands::update_library_sound_volume,
            commands::delete_library_sound,
            commands::preview_library_sound,
            commands::get_settings,
            commands::update_setting,
            commands::preview_overlay,
            commands::toggle_notifications_paused,
            commands::get_mcp_status,
            commands::reveal_in_explorer,
        ])
        .setup(|app| {
            // Phase 2: open + migrate + seed.
            let conn = db::init()?;
            // Phase 4: load settings into in-memory state. Phase 5 keeps the
            // connection alive in app state for sticker writes.
            let settings = db::load_settings(&conn)?;
            let start_minimized = settings.start_minimized;
            let want_autostart = settings.autostart;

            app.manage(AppState {
                settings: RwLock::new(settings),
                db: Mutex::new(conn),
            });

            tray::create_tray(app)?;
            overlay::register_overlay_listeners(app.handle());

            // Sync the persisted `autostart` setting with the actual Windows
            // Run-key state. Best-effort — failure here just means autostart
            // didn't toggle this session; the app still runs.
            let autostart_mgr = app.autolaunch();
            match autostart_mgr.is_enabled() {
                Ok(currently) => {
                    if currently != want_autostart {
                        let result = if want_autostart {
                            autostart_mgr.enable()
                        } else {
                            autostart_mgr.disable()
                        };
                        if let Err(e) = result {
                            log::warn!("autostart sync failed: {e}");
                        }
                    }
                }
                Err(e) => log::warn!("autostart query failed: {e}"),
            }

            // §13 Phase 8: respect start_minimized. If true, leave the
            // settings window hidden (it's already visible:false in conf;
            // this covers the case where some future change defaults it open).
            if !start_minimized {
                if let Some(window) = app.get_webview_window("settings") {
                    let _ = window.show();
                }
            }

            // Phase 3 + 4: pipe server with overlay dispatch on Tauri's tokio runtime.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = pipe::run(app_handle).await {
                    log::error!("pipe server died: {e}");
                    eprintln!("[silvia] pipe server died: {e}");
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn init_logging() {
    let dir = db::app_data_dir();
    fs::create_dir_all(&dir).expect("failed to create app data dir");
    let log_path = dir.join("app.log");

    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(&log_path)
        .expect("failed to open app.log");

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Pipe(Box::new(file)))
        .init();

    eprintln!("[silvia] log file at {}", log_path.display());
}
