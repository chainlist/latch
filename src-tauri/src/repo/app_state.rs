//! Key/value UI state that must survive a restart.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;

pub const LAST_LOCATION: &str = "last_location";
/// The extraction provider chosen in Settings (never its key).
pub const PROVIDER: &str = "provider";

pub fn get(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn.query_row("SELECT value FROM app_state WHERE key = ?1", params![key], |row| row.get(0)).optional()?)
}

pub fn set(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_state (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
