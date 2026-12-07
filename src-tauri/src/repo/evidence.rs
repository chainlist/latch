//! Source excerpts that support a card version.

use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::util::new_id;

/// An excerpt already resolved against its source text.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEvidence {
    pub source_id: String,
    /// UTF-8 byte offsets into `sources.raw_text`, end exclusive.
    pub start: i64,
    pub end: i64,
    pub excerpt: String,
    pub locator_url: Option<String>,
    pub timestamp_label: Option<String>,
    pub supports: Option<String>,
}

/// Inserts unless the same span already supports this version; returns the
/// new row id, or `None` for a duplicate.
pub fn insert(conn: &Connection, version_id: &str, evidence: &NewEvidence) -> AppResult<Option<String>> {
    let id = new_id();
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO evidence (id, version_id, source_id, start_offset, end_offset, excerpt,
                                         locator_url, timestamp_label, supports)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            version_id,
            evidence.source_id,
            evidence.start,
            evidence.end,
            evidence.excerpt,
            evidence.locator_url,
            evidence.timestamp_label,
            evidence.supports
        ],
    )?;
    Ok((inserted == 1).then_some(id))
}

/// Carries every excerpt of `from` forward to a new revision, so history
/// keeps its citations and the new revision keeps its support.
pub fn carry_forward(conn: &Connection, from_version: &str, to_version: &str) -> AppResult<()> {
    let mut select = conn.prepare(
        "SELECT source_id, start_offset, end_offset, excerpt, locator_url, timestamp_label, supports
         FROM evidence WHERE version_id = ?1",
    )?;
    let rows = select.query_map(params![from_version], |row| {
        Ok(NewEvidence {
            source_id: row.get(0)?,
            start: row.get(1)?,
            end: row.get(2)?,
            excerpt: row.get(3)?,
            locator_url: row.get(4)?,
            timestamp_label: row.get(5)?,
            supports: row.get(6)?,
        })
    })?;
    for evidence in rows {
        insert(conn, to_version, &evidence?)?;
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM evidence WHERE id = ?1", params![id])?;
    Ok(())
}
