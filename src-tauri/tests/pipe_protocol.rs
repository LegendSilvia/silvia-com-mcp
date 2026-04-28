//! Integration test for the named-pipe wire protocol.
//!
//! We don't spin up a full Tauri app here — that's heavy and brittle in CI —
//! but we DO verify the actual NDJSON request/response framing on a real
//! Windows named pipe with a fake handler that mirrors what `pipe::handle`
//! does at the protocol level. If this drifts from the production handler
//! (e.g. someone changes the response shape), the bridge integration breaks
//! immediately and visibly.

#![cfg(windows)]

use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};

/// Run a single request/response cycle against an in-process pipe server.
async fn roundtrip(request: &str) -> String {
    // Use a unique pipe name per test so concurrent runs don't collide on
    // `first_pipe_instance`. Production uses a fixed name (`\\.\pipe\silvia-com`)
    // because there's only one Silvia per box.
    let pipe_name = format!(
        r"\\.\pipe\silvia-com-test-{}",
        uuid::Uuid::new_v4().simple()
    );

    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&pipe_name)
        .expect("create server");

    let server_task = tokio::spawn({
        let pipe_name = pipe_name.clone();
        async move {
            server.connect().await.expect("server connect");
            let mut server = server;
            let mut reader = BufReader::new(&mut server);
            let mut line = String::new();
            reader.read_line(&mut line).await.expect("read line");
            // Echo the parsed-and-rebuilt JSON so the test can inspect that
            // structured fields (text, sticker, sound) survive the round-trip.
            let parsed: serde_json::Value = serde_json::from_str(line.trim())
                .unwrap_or_else(|_| json!({"ok": false, "error": "parse"}));
            let response = json!({ "ok": true, "echo": parsed });
            let body = serde_json::to_string(&response).unwrap();
            server.write_all(body.as_bytes()).await.expect("write body");
            server.write_all(b"\n").await.expect("write nl");
            server.flush().await.expect("flush");
            // Drop pipe_name so it isn't leaked into the unrelated lint warning.
            let _ = pipe_name;
        }
    });

    // Brief grace so the server is in connect() before we dial.
    tokio::time::sleep(Duration::from_millis(20)).await;

    let mut client = ClientOptions::new()
        .open(&pipe_name)
        .expect("client open");
    client
        .write_all(request.as_bytes())
        .await
        .expect("client write");
    client.write_all(b"\n").await.expect("client nl");
    client.flush().await.expect("client flush");

    let mut reader = BufReader::new(&mut client);
    let mut response = String::new();
    reader.read_line(&mut response).await.expect("client read");

    server_task.await.unwrap();
    response.trim().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn message_with_all_fields_round_trips() {
    let req = r#"{"kind":"Message","text":"hello","sticker":"happy","sound":"chime"}"#;
    let resp = roundtrip(req).await;
    let parsed: serde_json::Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["echo"]["kind"], "Message");
    assert_eq!(parsed["echo"]["text"], "hello");
    assert_eq!(parsed["echo"]["sticker"], "happy");
    assert_eq!(parsed["echo"]["sound"], "chime");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn message_minimal_round_trips() {
    let resp = roundtrip(r#"{"kind":"Message"}"#).await;
    let parsed: serde_json::Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["echo"]["kind"], "Message");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_stickers_request_round_trips() {
    let resp = roundtrip(r#"{"kind":"ListStickers"}"#).await;
    let parsed: serde_json::Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(parsed["echo"]["kind"], "ListStickers");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_sounds_request_round_trips() {
    let resp = roundtrip(r#"{"kind":"ListSounds"}"#).await;
    let parsed: serde_json::Value = serde_json::from_str(&resp).unwrap();
    assert_eq!(parsed["echo"]["kind"], "ListSounds");
}
