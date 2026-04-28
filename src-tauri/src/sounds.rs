//! Standalone sound library (Phase 10 add-on feature).
//!
//! Sounds live as first-class entries the user maintains in the "Sound Library"
//! tab — analogous to a soundboard. Stickers may reference a library sound as
//! their default playback (`stickers.sound_id`), and the MCP `Message` tool
//! gets an optional `sound` parameter so the agent can layer any library
//! sound on top of the current sticker for a one-off effect.
//!
//! Library deletion uses `ON DELETE SET NULL` against `stickers.sound_id` so
//! removing a sound never strands a sticker pointing at a missing FK.

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub file_path: String,
    pub volume: f32,
    pub created_at: String,
}

const SELECT_COLS: &str = "id, name, description, file_path, volume, created_at";

pub fn sounds_dir() -> PathBuf {
    crate::db::app_data_dir().join("sounds")
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Sound>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLS} FROM sounds ORDER BY name COLLATE NOCASE ASC"
    ))?;
    let rows = stmt.query_map([], sound_from_row)?;
    rows.collect()
}

/// Add one sound file to the library. Copies into `%APPDATA%/silvia-com-mcp/sounds/`
/// using the new sound's UUID as the filename, so deleting an entry can clean
/// up its backing file without touching neighbours.
pub fn add(
    conn: &Connection,
    source_path: &Path,
    description: Option<&str>,
    volume: f32,
) -> Result<Sound, Box<dyn std::error::Error>> {
    if !source_path.exists() {
        return Err(format!("source path missing: {}", source_path.display()).into());
    }

    let id = Uuid::new_v4().to_string();
    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("wav");
    let dest_dir = sounds_dir();
    fs::create_dir_all(&dest_dir)?;
    let dest_path = dest_dir.join(format!("{id}.{ext}"));
    fs::copy(source_path, &dest_path)?;

    let name = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sound")
        .to_string();
    let now = Utc::now().to_rfc3339();
    let file_path_str = dest_path.to_string_lossy().replace('\\', "/");
    let v = volume.clamp(0.0, 1.0);
    let desc_owned = trim_to_option(description);

    conn.execute(
        "INSERT INTO sounds (id, name, description, file_path, volume, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, name, desc_owned, file_path_str, v, now],
    )?;

    Ok(Sound {
        id,
        name,
        description: desc_owned,
        file_path: file_path_str,
        volume: v,
        created_at: now,
    })
}

/// Batch import. Best-effort: collects per-file errors but always returns
/// the successfully-added entries so a single bad WAV doesn't kill the
/// whole upload. Caller surfaces `errors` in the toast.
pub fn add_many(
    conn: &Connection,
    sources: &[PathBuf],
    default_volume: f32,
) -> (Vec<Sound>, Vec<String>) {
    let mut added = Vec::new();
    let mut errors = Vec::new();
    for src in sources {
        match add(conn, src, None, default_volume) {
            Ok(s) => added.push(s),
            Err(e) => errors.push(format!("{}: {e}", src.display())),
        }
    }
    (added, errors)
}

pub fn rename(conn: &Connection, id: &str, new_name: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sounds SET name = ?1 WHERE id = ?2",
        params![new_name, id],
    )?;
    Ok(())
}

pub fn update_description(
    conn: &Connection,
    id: &str,
    description: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sounds SET description = ?1 WHERE id = ?2",
        params![trim_to_option(description), id],
    )?;
    Ok(())
}

pub fn update_volume(conn: &Connection, id: &str, volume: f32) -> rusqlite::Result<()> {
    let v = volume.clamp(0.0, 1.0);
    conn.execute(
        "UPDATE sounds SET volume = ?1 WHERE id = ?2",
        params![v, id],
    )?;
    Ok(())
}

/// Delete a library sound. SQLite's `ON DELETE SET NULL` clears any
/// `stickers.sound_id` references, but we have to enable foreign-key
/// enforcement explicitly (rusqlite defaults to off).
pub fn delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    let file_path: Option<String> = conn
        .query_row("SELECT file_path FROM sounds WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;

    conn.execute("PRAGMA foreign_keys = ON", [])?;
    // Manual cascade — even with PRAGMA on, foreign_keys may be off in old DBs.
    conn.execute(
        "UPDATE stickers SET sound_id = NULL WHERE sound_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM sounds WHERE id = ?1", [id])?;

    if let Some(path) = file_path {
        let _ = fs::remove_file(&path);
    }
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Sound>> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM sounds WHERE id = ?1"),
        [id],
        sound_from_row,
    )
    .optional()
}

pub fn find_by_name(conn: &Connection, name: &str) -> rusqlite::Result<Option<Sound>> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM sounds WHERE name = ?1 COLLATE NOCASE LIMIT 1"),
        [name],
        sound_from_row,
    )
    .optional()
}

fn sound_from_row(row: &rusqlite::Row) -> rusqlite::Result<Sound> {
    let raw_path: String = row.get(3)?;
    Ok(Sound {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        // Same forward-slash normalization as stickers — keeps the asset-
        // protocol scope glob in tauri.conf.json matching consistently.
        file_path: raw_path.replace('\\', "/"),
        volume: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn trim_to_option(s: Option<&str>) -> Option<String> {
    s.map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    fn make_test_wav(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        // Minimal valid WAV header — content doesn't matter; we never decode in tests.
        let bytes = [
            b'R', b'I', b'F', b'F', 36, 0, 0, 0, b'W', b'A', b'V', b'E', b'f', b'm', b't', b' ',
            16, 0, 0, 0, 1, 0, 1, 0, 0x44, 0xAC, 0, 0, 0x88, 0x58, 0x01, 0, 2, 0, 16, 0, b'd',
            b'a', b't', b'a', 0, 0, 0, 0,
        ];
        fs::write(&p, &bytes).unwrap();
        p
    }

    #[test]
    fn add_then_list_then_find() {
        let dir = tempdir().unwrap();
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        // sounds_dir() points at %APPDATA% — override via env so we don't pollute.
        std::env::set_var("APPDATA", dir.path());
        let src = make_test_wav(dir.path(), "boop.wav");

        let s = add(&conn, &src, Some("Cute notification"), 0.5).unwrap();
        assert_eq!(s.name, "boop");
        assert_eq!(s.description.as_deref(), Some("Cute notification"));
        assert!((s.volume - 0.5).abs() < 1e-6);

        let listed = list(&conn).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, s.id);

        let by_name = find_by_name(&conn, "boop").unwrap().unwrap();
        assert_eq!(by_name.id, s.id);

        // Case-insensitive lookup (NOCASE collation).
        let by_name_ci = find_by_name(&conn, "BOOP").unwrap();
        assert!(by_name_ci.is_some());
    }

    #[test]
    fn update_description_and_volume() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let src = make_test_wav(dir.path(), "x.wav");
        let s = add(&conn, &src, None, 0.7).unwrap();

        update_description(&conn, &s.id, Some("  hello  ")).unwrap();
        let updated = find_by_id(&conn, &s.id).unwrap().unwrap();
        assert_eq!(updated.description.as_deref(), Some("hello"));

        update_description(&conn, &s.id, Some("   ")).unwrap();
        let cleared = find_by_id(&conn, &s.id).unwrap().unwrap();
        assert!(cleared.description.is_none());

        update_volume(&conn, &s.id, 1.5).unwrap();
        let v = find_by_id(&conn, &s.id).unwrap().unwrap();
        assert!((v.volume - 1.0).abs() < 1e-6, "should clamp to 1.0");
    }

    #[test]
    fn add_many_partial_failure() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let good = make_test_wav(dir.path(), "ok.wav");
        let missing = dir.path().join("missing.wav");

        let (added, errors) = add_many(&conn, &[good.clone(), missing.clone()], 0.7);
        assert_eq!(added.len(), 1);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("missing.wav"));
    }

    #[test]
    fn delete_clears_sticker_reference() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let src = make_test_wav(dir.path(), "x.wav");
        let s = add(&conn, &src, None, 0.7).unwrap();

        // Insert a sticker that points at the sound, then delete the sound and
        // confirm the sticker.sound_id was nulled.
        conn.execute(
            "INSERT INTO stickers (id, name, file_path, sound_id, is_default, sort_order, created_at) \
             VALUES ('stk1', 'happy', 'happy.png', ?1, 0, 0, '2026-01-01')",
            [&s.id],
        )
        .unwrap();

        delete(&conn, &s.id).unwrap();
        let sound_id: Option<String> = conn
            .query_row("SELECT sound_id FROM stickers WHERE id = 'stk1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(sound_id.is_none(), "sticker.sound_id should be nulled");
        assert!(find_by_id(&conn, &s.id).unwrap().is_none());
    }
}
