//! Immutable captures. A source row is written once and never updated.

use rusqlite::{params, Connection, OptionalExtension};

use super::found;
use crate::error::AppResult;
use crate::util::{new_id, now_utc};

pub struct NewSource<'a> {
    pub title: Option<&'a str>,
    pub event_date: Option<&'a str>,
    pub raw_text: &'a str,
    pub content_hash: &'a str,
    pub external_id: Option<&'a str>,
    pub source_url: Option<&'a str>,
}

pub fn find_by_hash(conn: &Connection, hash: &str) -> AppResult<Option<String>> {
    Ok(conn.query_row("SELECT id FROM sources WHERE content_hash = ?1", params![hash], |row| row.get(0)).optional()?)
}

pub fn insert(conn: &Connection, source: &NewSource<'_>) -> AppResult<String> {
    let id = new_id();
    conn.execute(
        "INSERT INTO sources (id, title, captured_at, event_date, raw_text, content_hash, external_id, source_url)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            source.title,
            now_utc(),
            source.event_date,
            source.raw_text,
            source.content_hash,
            source.external_id,
            source.source_url
        ],
    )?;
    Ok(id)
}

/// What the extraction provider is told about a source. Read only when a run
/// processes it.
pub struct SourceForRun {
    pub raw_text: String,
    pub title: Option<String>,
    pub event_date: Option<String>,
    pub url: Option<String>,
}

pub fn for_run(conn: &Connection, id: &str) -> AppResult<SourceForRun> {
    let row = conn
        .query_row("SELECT raw_text, title, event_date, source_url FROM sources WHERE id = ?1", params![id], |row| {
            Ok(SourceForRun { raw_text: row.get(0)?, title: row.get(1)?, event_date: row.get(2)?, url: row.get(3)? })
        })
        .optional()?;
    found(row, || format!("source {id}"))
}
