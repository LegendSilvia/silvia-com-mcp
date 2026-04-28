use crate::overlay::{self, ShowResult};
use crate::sounds;
use crate::state::AppState;
use crate::stickers;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

const PIPE_NAME: &str = r"\\.\pipe\silvia-com";

#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
enum Request {
    Message {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        sticker: Option<String>,
        #[serde(default)]
        sound: Option<String>,
    },
    ListStickers,
    ListSounds,
}

#[derive(Serialize)]
struct StickerSummary {
    name: String,
    description: Option<String>,
    is_default: bool,
}

#[derive(Serialize)]
struct SoundSummary {
    name: String,
    description: Option<String>,
}

fn list_sticker_summaries(app: &AppHandle) -> Result<Vec<StickerSummary>, String> {
    let state = app.state::<AppState>();
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    let stickers = stickers::list(&conn).map_err(|e| format!("list: {e}"))?;
    Ok(stickers
        .into_iter()
        .map(|s| StickerSummary {
            name: s.name,
            description: s.description,
            is_default: s.is_default,
        })
        .collect())
}

fn list_sound_summaries(app: &AppHandle) -> Result<Vec<SoundSummary>, String> {
    let state = app.state::<AppState>();
    let conn = state.db.lock().map_err(|e| format!("db lock: {e}"))?;
    let sounds = sounds::list(&conn).map_err(|e| format!("list: {e}"))?;
    Ok(sounds
        .into_iter()
        .map(|s| SoundSummary {
            name: s.name,
            description: s.description,
        })
        .collect())
}

pub async fn run(app: AppHandle) -> std::io::Result<()> {
    log::info!("pipe server starting on {}", PIPE_NAME);
    eprintln!("[silvia] pipe listening on {}", PIPE_NAME);

    // first_pipe_instance(true): fail loudly if a stale silvia-com-mcp.exe still
    // owns the pipe — better than silently splitting client connections between
    // duplicate processes. Phase 8 added tauri-plugin-single-instance for the
    // user-facing dedup; this guards against the rare case where a half-dead
    // previous process still holds the pipe handle.
    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(PIPE_NAME)?;

    loop {
        // Block until a client connects to this instance.
        server.connect().await?;
        let connected = server;

        // Standard Windows multi-instance pattern: each instance handles one client,
        // create the next instance immediately so the pipe stays accepting.
        server = ServerOptions::new().create(PIPE_NAME)?;

        let app = app.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(connected, app).await {
                log::warn!("pipe handler error: {e}");
            }
        });
    }
}

async fn handle(mut stream: NamedPipeServer, app: AppHandle) -> std::io::Result<()> {
    // One request per connection (Phase 9 wrapper is one-shot per call).
    let line = {
        let mut lines = BufReader::new(&mut stream).lines();
        match lines.next_line().await? {
            Some(line) => line,
            None => return Ok(()), // client disconnected without sending
        }
    };

    log::info!("pipe request: {line}");

    // Build response as a JSON Value so each request kind can shape its
    // own payload (Message returns {ok}, ListX returns {ok, items: [...]}).
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(Request::Message {
            text,
            sticker,
            sound,
        }) => match overlay::show_overlay(&app, text, sticker, sound).await {
            Ok(ShowResult::Shown) => json!({ "ok": true }),
            // Paused responds ok=true so the agent doesn't retry; the message
            // tells the agent the user explicitly muted notifications.
            Ok(ShowResult::Paused) => json!({
                "ok": true,
                "paused": true,
                "note": "notifications are paused; message was suppressed"
            }),
            Err(e) => {
                log::warn!("show_overlay failed: {e}");
                json!({ "ok": false, "error": format!("show failed: {e}") })
            }
        },
        Ok(Request::ListStickers) => match list_sticker_summaries(&app) {
            Ok(summaries) => json!({ "ok": true, "stickers": summaries }),
            Err(e) => {
                log::warn!("list stickers failed: {e}");
                json!({ "ok": false, "error": format!("list failed: {e}") })
            }
        },
        Ok(Request::ListSounds) => match list_sound_summaries(&app) {
            Ok(summaries) => json!({ "ok": true, "sounds": summaries }),
            Err(e) => {
                log::warn!("list sounds failed: {e}");
                json!({ "ok": false, "error": format!("list failed: {e}") })
            }
        },
        Err(e) => {
            log::warn!("pipe parse error: {e}");
            json!({ "ok": false, "error": format!("bad request: {e}") })
        }
    };

    let body = serde_json::to_string(&response).expect("response always serializes");
    log::info!("pipe response: {body}");

    stream.write_all(body.as_bytes()).await?;
    stream.write_all(b"\n").await?;
    stream.flush().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_message_with_all_optional_fields_omitted() {
        let r: Request = serde_json::from_str(r#"{"kind":"Message"}"#).unwrap();
        match r {
            Request::Message { text, sticker, sound } => {
                assert!(text.is_none() && sticker.is_none() && sound.is_none());
            }
            _ => panic!("expected Message"),
        }
    }

    #[test]
    fn parses_message_with_sound_only() {
        let r: Request =
            serde_json::from_str(r#"{"kind":"Message","sound":"chime"}"#).unwrap();
        match r {
            Request::Message { sound, .. } => assert_eq!(sound.as_deref(), Some("chime")),
            _ => panic!("expected Message"),
        }
    }

    #[test]
    fn parses_list_stickers_and_list_sounds() {
        let _: Request = serde_json::from_str(r#"{"kind":"ListStickers"}"#).unwrap();
        let _: Request = serde_json::from_str(r#"{"kind":"ListSounds"}"#).unwrap();
    }

    #[test]
    fn rejects_unknown_kind() {
        let r: Result<Request, _> = serde_json::from_str(r#"{"kind":"DoSomethingBad"}"#);
        assert!(r.is_err());
    }
}
