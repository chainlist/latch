//! Reverts the latest integration run as one atomic inverse batch. Sources
//! and the audit log are kept; the run is marked `undone` (spec 7, test A14).

use rusqlite::Connection;

use super::integrate::Change;
use crate::domain::RunStatus;
use crate::error::{AppError, AppResult};
use crate::repo::{cards, evidence, relations, runs, search, structure};

pub fn undo(conn: &Connection, run_id: &str) -> AppResult<()> {
    let run = runs::get(conn, run_id)?;
    if run.status != RunStatus::Completed {
        return Err(AppError::Conflict("Only a completed integration can be undone".into()));
    }
    // Later runs may build on this one, so only the newest can go back safely.
    let latest = runs::latest_completed(conn)?;
    if latest.map(|r| r.id).as_deref() != Some(run_id) {
        return Err(AppError::Conflict(
            "Only the latest integration can be undone: a later one may depend on it".into(),
        ));
    }
    let changes: Vec<Change> = match runs::changes_json(conn, run_id)? {
        Some(json) => serde_json::from_str(&json)?,
        None => Vec::new(),
    };
    for change in changes.iter().rev() {
        revert(conn, change)?;
    }
    runs::set_status(conn, run_id, RunStatus::Undone)
}

fn revert(conn: &Connection, change: &Change) -> AppResult<()> {
    match change {
        Change::Subject { id } => {
            search::remove(conn, search::SUBJECT, id)?;
            structure::delete_subject(conn, id)
        }
        Change::Zone { id } => {
            search::remove(conn, search::ZONE, id)?;
            structure::delete_zone(conn, id)
        }
        Change::Card { id } => {
            search::remove(conn, search::CARD, id)?;
            cards::delete_card(conn, id)
        }
        Change::Version { card_id, version_id, previous_version_id } => {
            cards::set_current(conn, card_id, Some(previous_version_id))?;
            cards::delete_version(conn, version_id)?;
            search::index_card(conn, card_id)
        }
        Change::Evidence { id } => evidence::delete(conn, id),
        Change::Membership { card_id, zone_id } => cards::delete_membership(conn, card_id, zone_id),
        Change::Relation { id } => relations::delete(conn, id),
        Change::SubjectRelation { id } => structure::delete_subject_relation(conn, id),
        Change::Overview { subject_id, previous } => {
            structure::set_overview(conn, subject_id, previous.as_deref()).map(|_| ())
        }
    }
}
