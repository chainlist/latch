//! Integration runs: the audit log of every attempt to integrate a source.

use rusqlite::{params, Connection, OptionalExtension, Row};

use super::found;
use crate::domain::run::ChangeSummary;
use crate::domain::RunStatus;
use crate::error::AppResult;
use crate::util::{new_id, now_utc};

#[derive(Debug, Clone)]
pub struct RunRecord {
    pub id: String,
    pub source_id: String,
    pub status: RunStatus,
    pub summary: ChangeSummary,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

const COLUMNS: &str = "id, source_id, status, summary_json, error, created_at, completed_at";

fn read(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    let summary: Option<String> = row.get(3)?;
    Ok(RunRecord {
        id: row.get(0)?,
        source_id: row.get(1)?,
        status: row.get(2)?,
        summary: summary.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default(),
        error: row.get(4)?,
        created_at: row.get(5)?,
        completed_at: row.get(6)?,
    })
}

/// Starts a run for a source, in the `processing` state.
pub fn insert(conn: &Connection, source_id: &str) -> AppResult<String> {
    let id = new_id();
    conn.execute(
        "INSERT INTO integration_runs (id, source_id, status, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, source_id, RunStatus::Processing, now_utc()],
    )?;
    Ok(id)
}

pub fn complete(
    conn: &Connection,
    id: &str,
    operations_json: &str,
    changes_json: &str,
    summary: &ChangeSummary,
) -> AppResult<()> {
    conn.execute(
        "UPDATE integration_runs
         SET status = ?2, operations_json = ?3, changes_json = ?4, summary_json = ?5, completed_at = ?6, error = NULL
         WHERE id = ?1",
        params![id, RunStatus::Completed, operations_json, changes_json, serde_json::to_string(summary)?, now_utc()],
    )?;
    Ok(())
}

pub fn fail(conn: &Connection, id: &str, error: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE integration_runs SET status = ?2, error = ?3, completed_at = ?4 WHERE id = ?1",
        params![id, RunStatus::Failed, error, now_utc()],
    )?;
    Ok(())
}

pub fn set_status(conn: &Connection, id: &str, status: RunStatus) -> AppResult<()> {
    conn.execute("UPDATE integration_runs SET status = ?2 WHERE id = ?1", params![id, status])?;
    Ok(())
}

pub fn get(conn: &Connection, id: &str) -> AppResult<RunRecord> {
    let sql = format!("SELECT {COLUMNS} FROM integration_runs WHERE id = ?1");
    found(conn.query_row(&sql, params![id], read).optional()?, || format!("integration run {id}"))
}

pub fn latest_for_source(conn: &Connection, source_id: &str) -> AppResult<Option<RunRecord>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM integration_runs WHERE source_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1"
    );
    Ok(conn.query_row(&sql, params![source_id], read).optional()?)
}

/// The most recent run that changed knowledge and has not been undone.
pub fn latest_completed(conn: &Connection) -> AppResult<Option<RunRecord>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM integration_runs WHERE status = ?1 ORDER BY completed_at DESC, rowid DESC LIMIT 1"
    );
    Ok(conn.query_row(&sql, params![RunStatus::Completed], read).optional()?)
}

pub fn changes_json(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    Ok(conn.query_row("SELECT changes_json FROM integration_runs WHERE id = ?1", params![id], |row| row.get(0))?)
}
