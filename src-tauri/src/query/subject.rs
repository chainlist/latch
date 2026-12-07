//! Level 2: a subject's purpose, its overview visuals, and every zone with a
//! few preview labels (spec 5.2).

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::visual::{self, VisualView};
use super::{read_subject, SubjectBadge, SUBJECT_COLUMNS};
use crate::db::all;
use crate::domain::limits::ZONE_PREVIEW_LABELS;
use crate::domain::{color_for_slot, RelationKind, VisualScope};
use crate::error::AppResult;
use crate::repo::found;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectView {
    pub subject: SubjectBadge,
    /// Overviews that synthesize the subject's cards.
    pub visuals: Vec<VisualView>,
    pub zones: Vec<ZonePreview>,
    pub related: Vec<RelatedSubject>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZonePreview {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    /// Stable per zone (spec 5.6): derived from its layout slot, which never
    /// changes, from the same palette as subjects.
    pub color_key: String,
    pub card_count: i64,
    /// Questions and unresolved or disputed claims.
    pub open_count: i64,
    pub previews: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedSubject {
    pub id: String,
    pub title: String,
    pub color_key: String,
    pub kind: RelationKind,
    pub inferred: bool,
    pub rationale: Option<String>,
    /// True when this subject is the relation's source.
    pub outgoing: bool,
}

pub fn get(conn: &Connection, id: &str) -> AppResult<SubjectView> {
    let subject = conn
        .query_row(
            &format!("SELECT {SUBJECT_COLUMNS} FROM subjects s WHERE s.id = ?1 AND s.archived_at IS NULL"),
            params![id],
            |row| read_subject(row, 0),
        )
        .optional()?;
    let subject = found(subject, || format!("subject {id}"))?;
    Ok(SubjectView {
        visuals: visual::for_owner(conn, VisualScope::Subject, id)?,
        zones: zones(conn, id)?,
        related: related(conn, id)?,
        subject,
    })
}

fn zones(conn: &Connection, subject_id: &str) -> AppResult<Vec<ZonePreview>> {
    let mut zones = all(
        conn,
        "SELECT z.id, z.title, z.description, z.layout_slot,
                (SELECT COUNT(*) FROM memberships m WHERE m.zone_id = z.id),
                (SELECT COUNT(*) FROM memberships m
                   JOIN cards c ON c.id = m.card_id
                   JOIN card_versions v ON v.id = c.current_version_id
                  WHERE m.zone_id = z.id
                    AND (c.type = 'question' OR v.epistemic_status IN ('unresolved', 'disputed')))
         FROM zones z WHERE z.subject_id = ?1 AND z.archived_at IS NULL ORDER BY z.layout_slot",
        params![subject_id],
        |row| {
            Ok(ZonePreview {
                id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                color_key: color_for_slot(row.get(3)?).to_string(),
                card_count: row.get(4)?,
                open_count: row.get(5)?,
                previews: Vec::new(),
            })
        },
    )?;
    let index: HashMap<String, usize> = zones.iter().enumerate().map(|(i, z)| (z.id.clone(), i)).collect();
    let previews = all(
        conn,
        "SELECT zone_id, title FROM (
            SELECT m.zone_id, v.title,
                   ROW_NUMBER() OVER (PARTITION BY m.zone_id ORDER BY m.is_primary DESC, m.layout_slot) AS n
            FROM memberships m
            JOIN zones z ON z.id = m.zone_id
            JOIN cards c ON c.id = m.card_id
            JOIN card_versions v ON v.id = c.current_version_id
            WHERE z.subject_id = ?1)
         WHERE n <= ?2 ORDER BY zone_id, n",
        params![subject_id, ZONE_PREVIEW_LABELS],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )?;
    for (zone_id, title) in previews {
        if let Some(zone) = index.get(&zone_id).and_then(|&i| zones.get_mut(i)) {
            zone.previews.push(title);
        }
    }
    Ok(zones)
}

fn related(conn: &Connection, subject_id: &str) -> AppResult<Vec<RelatedSubject>> {
    all(
        conn,
        "SELECT o.id, o.title, o.color_key, r.kind, r.inferred, r.rationale, r.from_subject_id = ?1
         FROM subject_relations r
         JOIN subjects o ON o.id = CASE WHEN r.from_subject_id = ?1 THEN r.to_subject_id ELSE r.from_subject_id END
         WHERE (r.from_subject_id = ?1 OR r.to_subject_id = ?1) AND o.archived_at IS NULL
         ORDER BY o.layout_slot",
        params![subject_id],
        |row| {
            Ok(RelatedSubject {
                id: row.get(0)?,
                title: row.get(1)?,
                color_key: row.get(2)?,
                kind: row.get(3)?,
                inferred: row.get(4)?,
                rationale: row.get(5)?,
                outgoing: row.get(6)?,
            })
        },
    )
}
