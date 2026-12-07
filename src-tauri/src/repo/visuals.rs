//! Visuals and their immutable revisions, like cards and card versions.

use rusqlite::{params, Connection, OptionalExtension};

use super::{exists, json_column};
use crate::domain::visual::VisualContent;
use crate::domain::{VisualScope, VisualType};
use crate::error::AppResult;
use crate::util::{new_id, normalize_key, now_utc};

pub struct CurrentVisual {
    pub version_id: String,
    pub revision: i64,
    pub scope: VisualScope,
    pub owner_id: String,
    pub content: VisualContent,
    /// The run that wrote this revision, if any.
    pub run_id: Option<String>,
}

/// Creates a visual with its first revision; returns `(visual_id, version_id)`.
pub fn insert(
    conn: &Connection,
    scope: VisualScope,
    owner_id: &str,
    content: &VisualContent,
    reason: Option<&str>,
    run_id: Option<&str>,
) -> AppResult<(String, String)> {
    let visual_id = new_id();
    let now = now_utc();
    conn.execute(
        "INSERT INTO visuals (id, scope, owner_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![visual_id, scope, owner_id, now],
    )?;
    let version_id = insert_version(conn, &visual_id, 1, content, reason, run_id)?;
    set_current(conn, &visual_id, Some(&version_id))?;
    Ok((visual_id, version_id))
}

pub fn insert_version(
    conn: &Connection,
    visual_id: &str,
    revision: i64,
    content: &VisualContent,
    reason: Option<&str>,
    run_id: Option<&str>,
) -> AppResult<String> {
    let id = new_id();
    conn.execute(
        "INSERT INTO visual_versions (id, visual_id, revision, content_json, reason, run_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, visual_id, revision, serde_json::to_string(content)?, reason, run_id, now_utc()],
    )?;
    Ok(id)
}

pub fn set_current(conn: &Connection, visual_id: &str, version_id: Option<&str>) -> AppResult<()> {
    conn.execute(
        "UPDATE visuals SET current_version_id = ?2, updated_at = ?3 WHERE id = ?1",
        params![visual_id, version_id, now_utc()],
    )?;
    Ok(())
}

/// Rewrites a revision written by the run that is still open (see
/// `cards::rewrite_version`).
pub fn rewrite_version(conn: &Connection, version_id: &str, content: &VisualContent) -> AppResult<()> {
    conn.execute(
        "UPDATE visual_versions SET content_json = ?2 WHERE id = ?1",
        params![version_id, serde_json::to_string(content)?],
    )?;
    Ok(())
}

pub fn current(conn: &Connection, visual_id: &str) -> AppResult<Option<CurrentVisual>> {
    Ok(conn
        .query_row(
            "SELECT v.id, v.revision, w.scope, w.owner_id, v.content_json, v.run_id
             FROM visuals w JOIN visual_versions v ON v.id = w.current_version_id
             WHERE w.id = ?1",
            params![visual_id],
            |row| {
                Ok(CurrentVisual {
                    version_id: row.get(0)?,
                    revision: row.get(1)?,
                    scope: row.get(2)?,
                    owner_id: row.get(3)?,
                    content: json_column(row, 4)?,
                    run_id: row.get(5)?,
                })
            },
        )
        .optional()?)
}

pub fn visual_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    exists(conn, "SELECT 1 FROM visuals WHERE id = ?1", params![id])
}

/// A visual of the same owner that draws the same thing (same type and
/// title once normalized). A model that re-creates an overview updates it.
pub fn find_equivalent(
    conn: &Connection,
    scope: VisualScope,
    owner_id: &str,
    visual_type: VisualType,
    title: &str,
) -> AppResult<Option<String>> {
    let wanted = normalize_key(title);
    let mut statement = conn.prepare_cached(
        "SELECT w.id, v.content_json FROM visuals w JOIN visual_versions v ON v.id = w.current_version_id
         WHERE w.scope = ?1 AND w.owner_id = ?2",
    )?;
    let mut rows = statement.query(params![scope, owner_id])?;
    while let Some(row) = rows.next()? {
        let content: VisualContent = json_column(row, 1)?;
        if content.visual_type == visual_type && normalize_key(&content.title) == wanted {
            return Ok(Some(row.get(0)?));
        }
    }
    Ok(None)
}

pub fn delete_version(conn: &Connection, version_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM visual_versions WHERE id = ?1", params![version_id])?;
    Ok(())
}

/// Removes a visual and all its revisions.
pub fn delete_visual(conn: &Connection, visual_id: &str) -> AppResult<()> {
    set_current(conn, visual_id, None)?;
    conn.execute("DELETE FROM visual_versions WHERE visual_id = ?1", params![visual_id])?;
    conn.execute("DELETE FROM visuals WHERE id = ?1", params![visual_id])?;
    Ok(())
}
