//! Public surface for unit tests. The binary entrypoint stays in `main.rs`;
//! this file just lets `cargo test` see the modules without dragging Tauri
//! initialization into the harness.
pub mod audio;
pub mod commands;
pub mod db;
pub mod overlay;
pub mod pipe;
pub mod sounds;
pub mod state;
pub mod stickers;
pub mod tray;
