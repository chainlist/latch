//! Data access. Every SQL statement that changes data lives here, one module
//! per table family, so the integration pipeline and the undo service share
//! the same writes. Read models for the screens live in `crate::query`.
//!
//! Functions take `&Connection`; a `Transaction` derefs to one, so the caller
//! decides the transaction boundary (normally `Db::write`).

pub mod app_state;
pub mod cards;
pub mod evidence;
pub mod relations;
pub mod reset;
pub mod runs;
pub mod search;
pub mod sources;
pub mod structure;
pub mod visuals;

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Params, Row};
use serde::de::DeserializeOwned;

use crate::error::{not_found, AppResult};
use crate::util::normalize_key;

/// Reads a JSON text column. A corrupt value surfaces as a conversion error
/// on that column, never as a panic.
pub(crate) fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|e| rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(e)))
}

/// The id of the first `(id, title)` row whose title matches `title` once
/// normalized. Used to reuse a subject or zone instead of creating a twin.
pub(crate) fn find_by_title(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    title: &str,
) -> AppResult<Option<String>> {
    let wanted = normalize_key(title);
    let mut statement = conn.prepare(sql)?;
    let mut rows = statement.query(params)?;
    while let Some(row) = rows.next()? {
        let candidate: String = row.get(1)?;
        if normalize_key(&candidate) == wanted {
            return Ok(Some(row.get(0)?));
        }
    }
    Ok(None)
}

/// Next free slot in an ordered set. Slots are never reused, so existing
/// items keep their place after anything is added (spec 5.6).
pub(crate) fn next_slot(conn: &Connection, sql: &str, params: impl Params) -> AppResult<i64> {
    Ok(conn.query_row(sql, params, |row| row.get::<_, Option<i64>>(0))?.map_or(0, |max| max + 1))
}

/// True when the row exists. `sql` must select a single column.
pub(crate) fn exists(conn: &Connection, sql: &str, params: impl Params) -> AppResult<bool> {
    Ok(conn.query_row(sql, params, |_| Ok(())).optional()?.is_some())
}

/// Fails with a readable not-found error when `value` is `None`.
pub(crate) fn found<T>(value: Option<T>, what: impl FnOnce() -> String) -> AppResult<T> {
    value.ok_or_else(|| not_found(what()))
}
