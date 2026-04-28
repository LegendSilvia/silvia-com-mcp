use crate::state::Settings;
use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;

const APP_DIR_NAME: &str = "silvia-com-mcp";
const DB_FILE_NAME: &str = "settings.db";

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sounds (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT,
    file_path   TEXT NOT NULL,
    volume      REAL NOT NULL DEFAULT 0.7,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stickers (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT,
    file_path   TEXT NOT NULL,
    sound_id    TEXT,
    is_default  INTEGER NOT NULL DEFAULT 0,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL,
    FOREIGN KEY (sound_id) REFERENCES sounds(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_stickers_sort ON stickers(sort_order);
CREATE INDEX IF NOT EXISTS idx_sounds_name ON sounds(name);
"#;

// Each value is a valid JSON literal — string defaults are quoted, numbers/bools/null are bare.
const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("theme", "\"silvia-dark\""),
    ("accent_color", "\"#c8a96a\""),
    ("bubble_bg", "\"#1a1a1f\""),
    ("bubble_text", "\"#f4ece0\""),
    ("text_scale", "1.0"),
    ("ui_scale", "1.0"),
    ("sticker_scale", "1.0"),
    ("duration_ms", "4500"),
    ("position", "\"bottom-right\""),
    ("edge_offset_px", "24"),
    ("start_minimized", "true"),
    ("autostart", "true"),
    ("default_sticker_id", "null"),
    ("sound_master_volume", "0.7"),
    ("sound_enabled", "true"),
    ("notifications_paused", "false"),
];

pub fn app_data_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").expect("APPDATA env var must be set on Windows");
    PathBuf::from(appdata).join(APP_DIR_NAME)
}

/// Open + initialize the canonical DB file (used by main; tests use `init_at`).
pub fn init() -> rusqlite::Result<Connection> {
    let dir = app_data_dir();
    fs::create_dir_all(dir.join("stickers")).expect("failed to create stickers directory");
    fs::create_dir_all(dir.join("sounds")).expect("failed to create sounds directory");

    let db_path = dir.join(DB_FILE_NAME);
    let conn = init_at(&db_path)?;

    eprintln!("[silvia] db ready at {}", db_path.display());
    Ok(conn)
}

/// Open + initialize a SQLite DB at an arbitrary path. Lets unit tests
/// run against a tempfile without touching `%APPDATA%`.
pub fn init_at(db_path: &std::path::Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(db_path)?;
    conn.execute_batch(SCHEMA)?;

    // Idempotent forward-compat migrations: pre-existing DBs may lack columns.
    // ALTER TABLE errors with "duplicate column name" once it's there — ignore.
    let _ = conn.execute("ALTER TABLE stickers ADD COLUMN description TEXT", []);
    let _ = conn.execute("ALTER TABLE sounds ADD COLUMN description TEXT", []);

    seed_defaults(&conn)?;
    Ok(conn)
}

fn seed_defaults(conn: &Connection) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)")?;
    for (key, value) in DEFAULT_SETTINGS {
        stmt.execute([*key, *value])?;
    }
    Ok(())
}

pub fn load_settings(conn: &Connection) -> Result<Settings, Box<dyn std::error::Error>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    // Reassemble all key/value rows into one JSON object, then deserialize the
    // whole thing into Settings — handles type conversion for free via serde.
    let mut json_map = serde_json::Map::new();
    for row in rows {
        let (key, value_json) = row?;
        let value: serde_json::Value = serde_json::from_str(&value_json)
            .map_err(|e| format!("setting {key:?}: invalid JSON ({e})"))?;
        json_map.insert(key, value);
    }

    let settings: Settings = serde_json::from_value(serde_json::Value::Object(json_map))?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn init_creates_tables_and_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.db");
        let conn = init_at(&path).unwrap();

        // All seeded settings present.
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count as usize, DEFAULT_SETTINGS.len());

        // Tables exist with the expected columns.
        let cols: Vec<String> = conn
            .prepare("PRAGMA table_info(sounds)")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for expected in ["id", "name", "description", "file_path", "volume", "created_at"] {
            assert!(cols.iter().any(|c| c == expected), "missing col: {expected}");
        }
    }

    #[test]
    fn init_is_idempotent() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.db");
        let _ = init_at(&path).unwrap();
        let conn = init_at(&path).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count as usize, DEFAULT_SETTINGS.len());
    }

    #[test]
    fn load_settings_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.db");
        let conn = init_at(&path).unwrap();
        let s = load_settings(&conn).unwrap();
        assert_eq!(s.theme, "silvia-dark");
        assert_eq!(s.duration_ms, 4500);
        assert!(!s.notifications_paused);
    }
}
