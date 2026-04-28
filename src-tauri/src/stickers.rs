use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sticker {
    pub id: String,
    pub name: String,
    /// Free-form text describing when the agent should pick this sticker
    /// (emotion, intent, situation). Inlined into the MCP `Message` tool
    /// description so Claude can choose per-message based on emotion.
    pub description: Option<String>,
    pub file_path: String,
    /// Foreign key into `sounds` (Sound Library) — the sticker's "default"
    /// soundtrack. Phase 10 made this a library reference rather than a
    /// per-sticker file, so editing the library doesn't strand stickers.
    pub sound_id: Option<String>,
    pub is_default: bool,
    pub sort_order: i64,
    pub created_at: String,
}

/// Result of resolving a sticker for the overlay. Distinguishes "user asked
/// for a name we couldn't find" (error) from "user didn't ask, no default
/// set yet" (placeholder fallback).
pub enum Resolved {
    Found(Sticker),
    NoDefault,
    NotFound(String),
}

const SELECT_COLS: &str =
    "id, name, description, file_path, sound_id, is_default, sort_order, created_at";

pub fn stickers_dir() -> PathBuf {
    crate::db::app_data_dir().join("stickers")
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Sticker>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLS} FROM stickers ORDER BY sort_order ASC, created_at ASC"
    ))?;
    let rows = stmt.query_map([], sticker_from_row)?;
    rows.collect()
}

pub fn add(
    conn: &Connection,
    source_path: &Path,
    description: Option<&str>,
) -> Result<Sticker, Box<dyn std::error::Error>> {
    if !source_path.exists() {
        return Err(format!("source path does not exist: {}", source_path.display()).into());
    }

    let id = Uuid::new_v4().to_string();
    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
    let dest_dir = stickers_dir();
    fs::create_dir_all(&dest_dir)?;
    let dest_path = dest_dir.join(format!("{id}.{ext}"));

    fs::copy(source_path, &dest_path)?;

    let name = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();
    let now = Utc::now().to_rfc3339();
    let sort_order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM stickers",
        [],
        |row| row.get(0),
    )?;
    let description_owned: Option<String> = description
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    // Store with forward slashes — see sticker_from_row for the rationale.
    let file_path_str = dest_path.to_string_lossy().replace('\\', "/");

    conn.execute(
        "INSERT INTO stickers (id, name, description, file_path, sound_id, is_default, sort_order, created_at) \
         VALUES (?1, ?2, ?3, ?4, NULL, 0, ?5, ?6)",
        params![
            id,
            name,
            description_owned,
            file_path_str,
            sort_order,
            now
        ],
    )?;

    Ok(Sticker {
        id,
        name,
        description: description_owned,
        file_path: file_path_str,
        sound_id: None,
        is_default: false,
        sort_order,
        created_at: now,
    })
}

pub fn rename(conn: &Connection, id: &str, new_name: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE stickers SET name = ?1 WHERE id = ?2",
        params![new_name, id],
    )?;
    Ok(())
}

/// Update the human-readable description (the agent-facing emotion/use-case).
/// Empty/whitespace-only input becomes NULL.
pub fn update_description(
    conn: &Connection,
    id: &str,
    description: Option<&str>,
) -> rusqlite::Result<()> {
    let value: Option<String> = description
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    conn.execute(
        "UPDATE stickers SET description = ?1 WHERE id = ?2",
        params![value, id],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    let file_path: Option<String> = conn
        .query_row(
            "SELECT file_path FROM stickers WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;

    conn.execute("DELETE FROM stickers WHERE id = ?1", [id])?;

    // Clear default_sticker_id if it pointed to this row (best-effort, JSON-encoded).
    let json_id = serde_json::Value::String(id.to_string()).to_string();
    conn.execute(
        "UPDATE settings SET value = 'null' WHERE key = 'default_sticker_id' AND value = ?1",
        [&json_id],
    )?;

    // Best-effort file cleanup; don't fail the delete if the file is missing.
    if let Some(path) = file_path {
        let _ = fs::remove_file(&path);
    }

    Ok(())
}

pub fn set_default(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE stickers SET is_default = 0", [])?;
    tx.execute("UPDATE stickers SET is_default = 1 WHERE id = ?1", [id])?;
    let json_id = serde_json::Value::String(id.to_string()).to_string();
    tx.execute(
        "UPDATE settings SET value = ?1 WHERE key = 'default_sticker_id'",
        [&json_id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn reorder(conn: &Connection, ids: &[String]) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (index, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE stickers SET sort_order = ?1 WHERE id = ?2",
            params![index as i64, id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn resolve(
    conn: &Connection,
    requested_name: Option<&str>,
    default_id: Option<&str>,
) -> rusqlite::Result<Resolved> {
    if let Some(name) = requested_name {
        return Ok(match find_by_name(conn, name)? {
            Some(s) => Resolved::Found(s),
            None => Resolved::NotFound(name.to_string()),
        });
    }

    if let Some(id) = default_id {
        if let Some(s) = find_by_id(conn, id)? {
            return Ok(Resolved::Found(s));
        }
    }

    if let Some(s) = find_first_default(conn)? {
        return Ok(Resolved::Found(s));
    }

    Ok(Resolved::NoDefault)
}

fn find_by_name(conn: &Connection, name: &str) -> rusqlite::Result<Option<Sticker>> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM stickers WHERE name = ?1 LIMIT 1"),
        [name],
        sticker_from_row,
    )
    .optional()
}

fn find_by_id(conn: &Connection, id: &str) -> rusqlite::Result<Option<Sticker>> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM stickers WHERE id = ?1"),
        [id],
        sticker_from_row,
    )
    .optional()
}

fn find_first_default(conn: &Connection) -> rusqlite::Result<Option<Sticker>> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM stickers WHERE is_default = 1 LIMIT 1"),
        [],
        sticker_from_row,
    )
    .optional()
}

/// Link an existing **library** sound to a sticker (Phase 10 model).
/// `sound_id` must reference a row in `sounds`; otherwise the FK constraint
/// would fire on read. Returns Ok even if a different sound was previously
/// linked — overwrites unconditionally.
pub fn attach_library_sound(
    conn: &Connection,
    sticker_id: &str,
    sound_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE stickers SET sound_id = ?1 WHERE id = ?2",
        params![sound_id, sticker_id],
    )?;
    Ok(())
}

/// Detach the sticker's default sound. Library entry is left untouched —
/// other stickers may still use it, and the user can re-link without re-uploading.
pub fn detach_sound(conn: &Connection, sticker_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE stickers SET sound_id = NULL WHERE id = ?1",
        [sticker_id],
    )?;
    Ok(())
}

fn sticker_from_row(row: &rusqlite::Row) -> rusqlite::Result<Sticker> {
    // Normalize backslashes → forward slashes so the URL `convertFileSrc`
    // produces matches the forward-slash scope glob in tauri.conf.json. Windows
    // filesystem APIs accept either separator, so `fs::copy`/`fs::remove_file`
    // still work fine on the same path string.
    let raw_path: String = row.get(3)?;
    Ok(Sticker {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        file_path: raw_path.replace('\\', "/"),
        sound_id: row.get(4)?,
        is_default: row.get::<_, i64>(5)? != 0,
        sort_order: row.get(6)?,
        created_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::sounds;
    use std::fs;
    use tempfile::tempdir;

    fn make_test_png(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        // Minimal 1x1 PNG.
        let bytes = [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
            0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 13, b'I',
            b'D', b'A', b'T', 0x78, 0x9C, 0x62, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
            0x0A, 0x2D, 0xB4, 0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
        ];
        fs::write(&p, &bytes).unwrap();
        p
    }

    fn make_test_wav(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        let bytes = [
            b'R', b'I', b'F', b'F', 36, 0, 0, 0, b'W', b'A', b'V', b'E', b'f', b'm', b't', b' ',
            16, 0, 0, 0, 1, 0, 1, 0, 0x44, 0xAC, 0, 0, 0x88, 0x58, 0x01, 0, 2, 0, 16, 0, b'd',
            b'a', b't', b'a', 0, 0, 0, 0,
        ];
        fs::write(&p, &bytes).unwrap();
        p
    }

    #[test]
    fn add_then_list() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let src = make_test_png(dir.path(), "happy.png");

        let s = add(&conn, &src, Some("Use when joyful")).unwrap();
        assert_eq!(s.name, "happy");
        assert_eq!(s.description.as_deref(), Some("Use when joyful"));
        assert!(!s.is_default);

        let listed = list(&conn).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, s.id);
    }

    #[test]
    fn rename_and_update_description() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let src = make_test_png(dir.path(), "x.png");
        let s = add(&conn, &src, None).unwrap();

        rename(&conn, &s.id, "renamed").unwrap();
        update_description(&conn, &s.id, Some(" some text ")).unwrap();
        let after = list(&conn).unwrap();
        assert_eq!(after[0].name, "renamed");
        assert_eq!(after[0].description.as_deref(), Some("some text"));

        update_description(&conn, &s.id, Some("")).unwrap();
        let after2 = list(&conn).unwrap();
        assert!(after2[0].description.is_none());
    }

    #[test]
    fn set_default_promotes_one_only() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let a = add(&conn, &make_test_png(dir.path(), "a.png"), None).unwrap();
        let b = add(&conn, &make_test_png(dir.path(), "b.png"), None).unwrap();

        set_default(&conn, &a.id).unwrap();
        let listed = list(&conn).unwrap();
        let a_after = listed.iter().find(|s| s.id == a.id).unwrap();
        let b_after = listed.iter().find(|s| s.id == b.id).unwrap();
        assert!(a_after.is_default);
        assert!(!b_after.is_default);

        set_default(&conn, &b.id).unwrap();
        let listed2 = list(&conn).unwrap();
        let count_default = listed2.iter().filter(|s| s.is_default).count();
        assert_eq!(count_default, 1);
    }

    #[test]
    fn reorder_persists() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let a = add(&conn, &make_test_png(dir.path(), "a.png"), None).unwrap();
        let b = add(&conn, &make_test_png(dir.path(), "b.png"), None).unwrap();
        let c = add(&conn, &make_test_png(dir.path(), "c.png"), None).unwrap();

        reorder(&conn, &[c.id.clone(), a.id.clone(), b.id.clone()]).unwrap();
        let listed = list(&conn).unwrap();
        assert_eq!(listed[0].id, c.id);
        assert_eq!(listed[1].id, a.id);
        assert_eq!(listed[2].id, b.id);
    }

    #[test]
    fn resolve_priority() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let a = add(&conn, &make_test_png(dir.path(), "happy.png"), None).unwrap();
        let _b = add(&conn, &make_test_png(dir.path(), "sad.png"), None).unwrap();

        // Explicit name wins.
        match resolve(&conn, Some("happy"), None).unwrap() {
            Resolved::Found(s) => assert_eq!(s.id, a.id),
            _ => panic!("expected Found"),
        }
        // Unknown name yields NotFound, not silent fallback.
        match resolve(&conn, Some("unknown"), None).unwrap() {
            Resolved::NotFound(n) => assert_eq!(n, "unknown"),
            _ => panic!("expected NotFound"),
        }
        // No name + no default + no flagged sticker → NoDefault.
        assert!(matches!(
            resolve(&conn, None, None).unwrap(),
            Resolved::NoDefault
        ));
        // Flagged default kicks in even without default_id.
        set_default(&conn, &a.id).unwrap();
        match resolve(&conn, None, None).unwrap() {
            Resolved::Found(s) => assert_eq!(s.id, a.id),
            _ => panic!("expected Found via is_default flag"),
        }
    }

    #[test]
    fn attach_library_sound_then_detach() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let sticker = add(&conn, &make_test_png(dir.path(), "x.png"), None).unwrap();
        let sound = sounds::add(&conn, &make_test_wav(dir.path(), "ping.wav"), None, 0.7).unwrap();

        attach_library_sound(&conn, &sticker.id, &sound.id).unwrap();
        let listed = list(&conn).unwrap();
        assert_eq!(listed[0].sound_id.as_deref(), Some(sound.id.as_str()));

        detach_sound(&conn, &sticker.id).unwrap();
        let listed2 = list(&conn).unwrap();
        assert!(listed2[0].sound_id.is_none());

        // Library entry should still exist after detach (this is the key
        // behavioural change vs the pre-Phase-10 model).
        assert!(sounds::find_by_id(&conn, &sound.id).unwrap().is_some());
    }

    #[test]
    fn delete_sticker_clears_default_setting() {
        let dir = tempdir().unwrap();
        std::env::set_var("APPDATA", dir.path());
        let conn = db::init_at(&dir.path().join("t.db")).unwrap();
        let s = add(&conn, &make_test_png(dir.path(), "x.png"), None).unwrap();
        set_default(&conn, &s.id).unwrap();

        delete(&conn, &s.id).unwrap();

        let val: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'default_sticker_id'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(val, "null");
    }
}
