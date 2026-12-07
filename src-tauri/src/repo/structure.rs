//! Subjects, zones and the subject relations between them: the stable
//! spatial frame of the map.

use rusqlite::{params, Connection, OptionalExtension};

use super::{exists, find_by_title, next_slot};
use crate::domain::{color_for_slot, RelationKind};
use crate::error::AppResult;
use crate::util::{new_id, now_utc};

pub fn insert_subject(conn: &Connection, title: &str, description: Option<&str>) -> AppResult<String> {
    let id = new_id();
    // Archived subjects keep their slot too: slots are never reused.
    let slot = next_slot(conn, "SELECT MAX(layout_slot) FROM subjects", [])?;
    let now = now_utc();
    conn.execute(
        "INSERT INTO subjects (id, title, description, color_key, layout_slot, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, title, description, color_for_slot(slot), slot, now],
    )?;
    Ok(id)
}

pub fn insert_zone(conn: &Connection, subject_id: &str, title: &str, description: Option<&str>) -> AppResult<String> {
    let id = new_id();
    let slot = next_slot(conn, "SELECT MAX(layout_slot) FROM zones WHERE subject_id = ?1", params![subject_id])?;
    let now = now_utc();
    conn.execute(
        "INSERT INTO zones (id, subject_id, title, description, layout_slot, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, subject_id, title, description, slot, now],
    )?;
    touch_subject(conn, subject_id)?;
    Ok(id)
}

pub fn find_subject_by_title(conn: &Connection, title: &str) -> AppResult<Option<String>> {
    find_by_title(conn, "SELECT id, title FROM subjects WHERE archived_at IS NULL", [], title)
}

pub fn find_zone_by_title(conn: &Connection, subject_id: &str, title: &str) -> AppResult<Option<String>> {
    find_by_title(
        conn,
        "SELECT id, title FROM zones WHERE subject_id = ?1 AND archived_at IS NULL",
        params![subject_id],
        title,
    )
}

pub fn subject_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    exists(conn, "SELECT 1 FROM subjects WHERE id = ?1 AND archived_at IS NULL", params![id])
}

/// The subject a live zone belongs to.
pub fn zone_subject(conn: &Connection, zone_id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT subject_id FROM zones WHERE id = ?1 AND archived_at IS NULL", params![zone_id], |row| {
            row.get(0)
        })
        .optional()?)
}

/// The subject of a card's primary place.
pub fn card_subject(conn: &Connection, card_id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT z.subject_id FROM memberships m JOIN zones z ON z.id = m.zone_id
             WHERE m.card_id = ?1 AND m.is_primary = 1",
            params![card_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// The subject of the card an excerpt supports.
pub fn evidence_subject(conn: &Connection, evidence_id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT z.subject_id FROM evidence e
             JOIN card_versions v ON v.id = e.version_id
             JOIN memberships m ON m.card_id = v.card_id AND m.is_primary = 1
             JOIN zones z ON z.id = m.zone_id
             WHERE e.id = ?1",
            params![evidence_id],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn touch_subject(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("UPDATE subjects SET updated_at = ?2 WHERE id = ?1", params![id, now_utc()])?;
    Ok(())
}

/// Sets the card whose diagram is the subject's overview; returns the
/// previous one so the change can be undone.
pub fn set_overview(conn: &Connection, subject_id: &str, card_id: Option<&str>) -> AppResult<Option<String>> {
    let previous: Option<String> =
        conn.query_row("SELECT overview_card_id FROM subjects WHERE id = ?1", params![subject_id], |row| row.get(0))?;
    conn.execute(
        "UPDATE subjects SET overview_card_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![subject_id, card_id, now_utc()],
    )?;
    Ok(previous)
}

/// Inserts a subject relation unless the same one exists; `None` when it did.
pub fn insert_subject_relation(
    conn: &Connection,
    from: &str,
    to: &str,
    kind: RelationKind,
    inferred: bool,
    rationale: Option<&str>,
) -> AppResult<Option<String>> {
    let id = new_id();
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO subject_relations (id, from_subject_id, to_subject_id, kind, inferred, rationale)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, from, to, kind, inferred, rationale],
    )?;
    Ok((inserted == 1).then_some(id))
}

pub fn delete_subject(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM subject_relations WHERE from_subject_id = ?1 OR to_subject_id = ?1", params![id])?;
    conn.execute("DELETE FROM subjects WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn delete_zone(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM zones WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn delete_subject_relation(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM subject_relations WHERE id = ?1", params![id])?;
    Ok(())
}
