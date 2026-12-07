//! Source excerpts that support a card version (one row per excerpt and
//! revision; the revision's claims name the rows they rest on).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::util::new_id;

/// An excerpt already resolved against its source text. Also stored as JSON
/// for the excerpts that state a relation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEvidence {
    pub source_id: String,
    /// UTF-8 byte offsets into `sources.raw_text`, end exclusive.
    pub start: i64,
    pub end: i64,
    pub excerpt: String,
    pub locator_url: Option<String>,
    pub timestamp_label: Option<String>,
}

impl NewEvidence {
    /// The same place in the same source, whatever locator came with it.
    pub fn same_span(&self, other: &NewEvidence) -> bool {
        self.source_id == other.source_id && self.start == other.start && self.end == other.end
    }
}

const COLUMNS: &str = "source_id, start_offset, end_offset, excerpt, locator_url, timestamp_label";

/// Reads [`COLUMNS`] starting at column `first`.
fn read(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<NewEvidence> {
    Ok(NewEvidence {
        source_id: row.get(first)?,
        start: row.get(first + 1)?,
        end: row.get(first + 2)?,
        excerpt: row.get(first + 3)?,
        locator_url: row.get(first + 4)?,
        timestamp_label: row.get(first + 5)?,
    })
}

/// Adds the excerpt to a revision unless that span is already there;
/// returns the row id either way.
pub fn insert(conn: &Connection, version_id: &str, evidence: &NewEvidence) -> AppResult<String> {
    let id = new_id();
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO evidence (id, version_id, source_id, start_offset, end_offset, excerpt,
                                         locator_url, timestamp_label)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            version_id,
            evidence.source_id,
            evidence.start,
            evidence.end,
            evidence.excerpt,
            evidence.locator_url,
            evidence.timestamp_label
        ],
    )?;
    if inserted == 1 {
        return Ok(id);
    }
    Ok(conn.query_row(
        "SELECT id FROM evidence WHERE version_id = ?1 AND source_id = ?2 AND start_offset = ?3 AND end_offset = ?4",
        params![version_id, evidence.source_id, evidence.start, evidence.end],
        |row| row.get(0),
    )?)
}

/// An existing excerpt, to cite it again in another revision.
pub fn get(conn: &Connection, id: &str) -> AppResult<Option<NewEvidence>> {
    let sql = format!("SELECT {COLUMNS} FROM evidence WHERE id = ?1");
    Ok(conn.query_row(&sql, params![id], |row| read(row, 0)).optional()?)
}

/// Every excerpt of a revision, by row id.
pub fn of_version(conn: &Connection, version_id: &str) -> AppResult<Vec<(String, NewEvidence)>> {
    let sql = format!("SELECT id, {COLUMNS} FROM evidence WHERE version_id = ?1 ORDER BY start_offset");
    let mut statement = conn.prepare_cached(&sql)?;
    let rows = statement.query_map(params![version_id], |row| Ok((row.get(0)?, read(row, 1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Clears a revision written by the open run before it is rewritten.
pub fn delete_for_version(conn: &Connection, version_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM evidence WHERE version_id = ?1", params![version_id])?;
    Ok(())
}
