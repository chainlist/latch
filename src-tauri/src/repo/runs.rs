//! Integration runs: the audit log of every attempt to integrate a source.

use rusqlite::{params, Connection, OptionalExtension, Row};

use serde::de::DeserializeOwned;

use super::found;
use crate::domain::run::{ChangeSummary, CoverageEntry, RunWarning, StepReport, Usage};
use crate::domain::{PipelineStep, RunStatus, StepStatus};
use crate::error::AppResult;
use crate::util::{new_id, now_utc};

/// The provider contract new runs are applied under (`integration::proposal`).
pub const CONTRACT_VERSION: i64 = 3;
/// The oldest contract whose runs this version can undo. Contract 3 split
/// the provider call in three steps but records changes as contract 2 did.
const UNDOABLE_SINCE: i64 = 2;

#[derive(Debug, Clone)]
pub struct RunRecord {
    pub id: String,
    pub source_id: String,
    pub status: RunStatus,
    pub summary: ChangeSummary,
    pub coverage: Vec<CoverageEntry>,
    pub warnings: Vec<RunWarning>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    /// What each provider call did and consumed, in step order.
    pub steps: Vec<StepReport>,
}

const COLUMNS: &str = "id, source_id, status, summary_json, coverage_json, warnings_json, error, created_at, \
                       completed_at, usage_json, steps_json";

/// An optional JSON column of a run, read leniently: the audit log must stay
/// readable even if a column from an older version no longer parses.
fn lenient<T: DeserializeOwned + Default>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let json: Option<String> = row.get(index)?;
    Ok(json.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default())
}

fn read(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    let status: RunStatus = row.get(2)?;
    let mut steps: Vec<StepReport> = lenient(row, 10)?;
    // A run made before the split was one call, which did what integration
    // does now.
    if steps.is_empty() {
        if let Some(usage) = lenient::<Option<Usage>>(row, 9)? {
            let outcome = if status == RunStatus::Failed { StepStatus::Failed } else { StepStatus::Done };
            steps.push(StepReport { usage: Some(usage), ..StepReport::new(PipelineStep::Integration, outcome) });
        }
    }
    Ok(RunRecord {
        id: row.get(0)?,
        source_id: row.get(1)?,
        status,
        summary: lenient(row, 3)?,
        coverage: lenient(row, 4)?,
        warnings: lenient(row, 5)?,
        error: row.get(6)?,
        created_at: row.get(7)?,
        completed_at: row.get(8)?,
        steps,
    })
}

/// Starts a run for a source, in the `processing` state.
pub fn insert(conn: &Connection, source_id: &str) -> AppResult<String> {
    let id = new_id();
    conn.execute(
        "INSERT INTO integration_runs (id, source_id, status, created_at, contract_version)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, source_id, RunStatus::Processing, now_utc(), CONTRACT_VERSION],
    )?;
    Ok(id)
}

/// What a completed run records: the answers as received (one JSON object
/// keyed by step), the reversible changes, their counts, and the model's
/// coverage and warnings.
pub struct Completion<'a> {
    pub proposal_json: &'a str,
    pub changes_json: &'a str,
    pub summary: &'a ChangeSummary,
    pub coverage: &'a [CoverageEntry],
    pub warnings: &'a [RunWarning],
}

pub fn complete(conn: &Connection, id: &str, done: &Completion<'_>) -> AppResult<()> {
    conn.execute(
        "UPDATE integration_runs
         SET status = ?2, operations_json = ?3, changes_json = ?4, summary_json = ?5, coverage_json = ?6,
             warnings_json = ?7, completed_at = ?8, error = NULL
         WHERE id = ?1",
        params![
            id,
            RunStatus::Completed,
            done.proposal_json,
            done.changes_json,
            serde_json::to_string(done.summary)?,
            serde_json::to_string(done.coverage)?,
            serde_json::to_string(done.warnings)?,
            now_utc()
        ],
    )?;
    Ok(())
}

/// Records the steps so far, as each one ends: what was billed stays on
/// record even if a later step fails.
pub fn record_steps(conn: &Connection, id: &str, steps: &[StepReport]) -> AppResult<()> {
    conn.execute(
        "UPDATE integration_runs SET steps_json = ?2 WHERE id = ?1",
        params![id, serde_json::to_string(steps)?],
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

/// The most recent run that changed knowledge and has not been undone, if
/// this version can undo it (runs of the first contract cannot be).
pub fn latest_completed(conn: &Connection) -> AppResult<Option<RunRecord>> {
    let sql = format!(
        "SELECT {COLUMNS}, contract_version FROM integration_runs WHERE status = ?1
         ORDER BY completed_at DESC, rowid DESC LIMIT 1"
    );
    let latest = conn
        .query_row(&sql, params![RunStatus::Completed], |row| Ok((read(row)?, row.get::<_, i64>(11)?)))
        .optional()?;
    Ok(latest.filter(|(_, contract)| (UNDOABLE_SINCE..=CONTRACT_VERSION).contains(contract)).map(|(run, _)| run))
}

pub fn changes_json(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    Ok(conn.query_row("SELECT changes_json FROM integration_runs WHERE id = ?1", params![id], |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn usage(model: &str) -> Usage {
        Usage {
            model: model.into(),
            input_tokens: 10,
            cached_input_tokens: 0,
            output_tokens: 5,
            reasoning_tokens: 0,
            estimated_cost_usd: None,
        }
    }

    #[test]
    fn steps_are_kept_and_a_run_from_before_the_split_reads_as_one_step() {
        let db = Db::in_memory().unwrap();
        let (now, before) = db
            .write(|tx| {
                tx.execute(
                    "INSERT INTO sources (id, captured_at, raw_text, content_hash) VALUES ('s', 'x', 't', 'h')",
                    [],
                )?;
                let now = insert(tx, "s")?;
                let extraction = StepReport {
                    usage: Some(usage("gpt-6-luna")),
                    ..StepReport::new(PipelineStep::Extraction, StepStatus::Done)
                };
                record_steps(tx, &now, &[extraction])?;
                let before = insert(tx, "s")?;
                tx.execute(
                    "UPDATE integration_runs SET usage_json = ?2, contract_version = 2 WHERE id = ?1",
                    params![before, serde_json::to_string(&usage("gpt-6.2-sol"))?],
                )?;
                fail(tx, &before, "Cut off")?;
                Ok((now, before))
            })
            .unwrap();
        let now = db.read(|conn| get(conn, &now)).unwrap();
        assert_eq!(now.steps.len(), 1);
        assert_eq!(now.steps[0].usage.as_ref().unwrap().model, "gpt-6-luna");
        let before = db.read(|conn| get(conn, &before)).unwrap();
        let expected = StepReport {
            usage: Some(usage("gpt-6.2-sol")),
            ..StepReport::new(PipelineStep::Integration, StepStatus::Failed)
        };
        assert_eq!(before.steps, [expected]);
    }
}
