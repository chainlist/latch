//! Cards, their immutable versions and their zone memberships.

use rusqlite::{params, Connection, OptionalExtension};

use super::{exists, json_column, next_slot};
use crate::domain::payload::CardPayload;
use crate::domain::{CardType, EpistemicStatus, LifecycleStatus};
use crate::error::AppResult;
use crate::util::{new_id, normalize_key, now_utc};

/// The content of one revision.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionContent {
    pub title: String,
    pub summary: String,
    pub payload: CardPayload,
    pub epistemic_status: EpistemicStatus,
    pub lifecycle_status: LifecycleStatus,
    pub effective_date: Option<String>,
}

pub struct CurrentVersion {
    pub version_id: String,
    pub revision: i64,
    pub card_type: CardType,
    pub content: VersionContent,
}

/// Creates a card with its first revision; returns `(card_id, version_id)`.
pub fn insert_card(
    conn: &Connection,
    card_type: CardType,
    content: &VersionContent,
    run_id: Option<&str>,
) -> AppResult<(String, String)> {
    let card_id = new_id();
    let now = now_utc();
    conn.execute(
        "INSERT INTO cards (id, type, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![card_id, card_type, now],
    )?;
    let version_id = insert_version(conn, &card_id, 1, content, None, run_id)?;
    set_current(conn, &card_id, Some(&version_id))?;
    Ok((card_id, version_id))
}

pub fn insert_version(
    conn: &Connection,
    card_id: &str,
    revision: i64,
    content: &VersionContent,
    reason: Option<&str>,
    run_id: Option<&str>,
) -> AppResult<String> {
    let id = new_id();
    conn.execute(
        "INSERT INTO card_versions (id, card_id, revision, title, summary, payload_json, epistemic_status,
                                    lifecycle_status, effective_date, reason, run_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            card_id,
            revision,
            content.title,
            content.summary,
            serde_json::to_string(&content.payload)?,
            content.epistemic_status,
            content.lifecycle_status,
            content.effective_date,
            reason,
            run_id,
            now_utc()
        ],
    )?;
    Ok(id)
}

pub fn set_current(conn: &Connection, card_id: &str, version_id: Option<&str>) -> AppResult<()> {
    conn.execute(
        "UPDATE cards SET current_version_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![card_id, version_id, now_utc()],
    )?;
    Ok(())
}

pub fn current(conn: &Connection, card_id: &str) -> AppResult<Option<CurrentVersion>> {
    Ok(conn
        .query_row(
            "SELECT v.id, v.revision, c.type, v.title, v.summary, v.payload_json, v.epistemic_status,
                    v.lifecycle_status, v.effective_date
             FROM cards c JOIN card_versions v ON v.id = c.current_version_id
             WHERE c.id = ?1",
            params![card_id],
            |row| {
                Ok(CurrentVersion {
                    version_id: row.get(0)?,
                    revision: row.get(1)?,
                    card_type: row.get(2)?,
                    content: VersionContent {
                        title: row.get(3)?,
                        summary: row.get(4)?,
                        payload: json_column(row, 5)?,
                        epistemic_status: row.get(6)?,
                        lifecycle_status: row.get(7)?,
                        effective_date: row.get(8)?,
                    },
                })
            },
        )
        .optional()?)
}

/// Rewrites the payload of a revision written in the same, still open,
/// transaction (diagram refs resolved once the whole proposal is known).
/// Committed revisions are immutable and never passed here.
pub fn set_payload(conn: &Connection, version_id: &str, payload: &CardPayload) -> AppResult<()> {
    conn.execute(
        "UPDATE card_versions SET payload_json = ?2 WHERE id = ?1",
        params![version_id, serde_json::to_string(payload)?],
    )?;
    Ok(())
}

pub fn card_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    exists(conn, "SELECT 1 FROM cards WHERE id = ?1", params![id])
}

/// A card in `zone_id` that states the same thing (same type, title and
/// summary once normalized). Restating a claim must not duplicate it.
pub fn find_equivalent(
    conn: &Connection,
    zone_id: &str,
    card_type: CardType,
    title: &str,
    summary: &str,
) -> AppResult<Option<String>> {
    let wanted = (normalize_key(title), normalize_key(summary));
    let mut statement = conn.prepare(
        "SELECT c.id, v.title, v.summary
         FROM memberships m
         JOIN cards c ON c.id = m.card_id
         JOIN card_versions v ON v.id = c.current_version_id
         WHERE m.zone_id = ?1 AND c.type = ?2",
    )?;
    let mut rows = statement.query(params![zone_id, card_type])?;
    while let Some(row) = rows.next()? {
        let candidate = (normalize_key(&row.get::<_, String>(1)?), normalize_key(&row.get::<_, String>(2)?));
        if candidate == wanted {
            return Ok(Some(row.get(0)?));
        }
    }
    Ok(None)
}

/// Adds a card to a zone unless it is already there; true when added.
pub fn add_membership(conn: &Connection, card_id: &str, zone_id: &str, primary: bool) -> AppResult<bool> {
    let slot = next_slot(conn, "SELECT MAX(layout_slot) FROM memberships WHERE zone_id = ?1", params![zone_id])?;
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO memberships (card_id, zone_id, is_primary, layout_slot) VALUES (?1, ?2, ?3, ?4)",
        params![card_id, zone_id, primary, slot],
    )?;
    Ok(inserted == 1)
}

pub fn delete_membership(conn: &Connection, card_id: &str, zone_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM memberships WHERE card_id = ?1 AND zone_id = ?2", params![card_id, zone_id])?;
    Ok(())
}

/// Removes one revision and the evidence attached to it.
pub fn delete_version(conn: &Connection, version_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM evidence WHERE version_id = ?1", params![version_id])?;
    conn.execute("DELETE FROM card_versions WHERE id = ?1", params![version_id])?;
    Ok(())
}

/// Removes a card and everything that only exists because of it.
pub fn delete_card(conn: &Connection, card_id: &str) -> AppResult<()> {
    set_current(conn, card_id, None)?;
    conn.execute("UPDATE subjects SET overview_card_id = NULL WHERE overview_card_id = ?1", params![card_id])?;
    conn.execute(
        "DELETE FROM evidence WHERE version_id IN (SELECT id FROM card_versions WHERE card_id = ?1)",
        params![card_id],
    )?;
    conn.execute("DELETE FROM card_versions WHERE card_id = ?1", params![card_id])?;
    conn.execute("DELETE FROM memberships WHERE card_id = ?1", params![card_id])?;
    conn.execute("DELETE FROM relations WHERE from_card_id = ?1 OR to_card_id = ?1", params![card_id])?;
    conn.execute("DELETE FROM cards WHERE id = ?1", params![card_id])?;
    Ok(())
}
