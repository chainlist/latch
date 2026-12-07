//! Level 1: the global overview. Subjects in their stable slots, each with
//! a bounded list of zone labels (spec 5.1 and 5.6).

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::{read_subject, Label, SubjectBadge, SUBJECT_COLUMNS};
use crate::db::all;
use crate::domain::limits::MAP_VISIBLE_ZONES;
use crate::domain::RelationKind;
use crate::error::AppResult;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapView {
    pub subjects: Vec<SubjectTile>,
    pub links: Vec<SubjectLink>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectTile {
    #[serde(flatten)]
    pub subject: SubjectBadge,
    /// The first zones in slot order; the rest are counted, never hidden
    /// from navigation (the subject view lists them all).
    pub zones: Vec<Label>,
    pub zone_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectLink {
    pub from_id: String,
    pub to_id: String,
    pub kind: RelationKind,
    pub inferred: bool,
    pub rationale: Option<String>,
}

pub fn get(conn: &Connection) -> AppResult<MapView> {
    let mut subjects = all(
        conn,
        &format!("SELECT {SUBJECT_COLUMNS} FROM subjects s WHERE s.archived_at IS NULL ORDER BY s.layout_slot"),
        [],
        |row| Ok(SubjectTile { subject: read_subject(row, 0)?, zones: Vec::new(), zone_count: 0 }),
    )?;
    let index: HashMap<String, usize> =
        subjects.iter().enumerate().map(|(i, tile)| (tile.subject.id.clone(), i)).collect();
    let zones = all(
        conn,
        "SELECT z.subject_id, z.id, z.title FROM zones z WHERE z.archived_at IS NULL
         ORDER BY z.subject_id, z.layout_slot",
        [],
        |row| Ok((row.get::<_, String>(0)?, Label { id: row.get(1)?, title: row.get(2)? })),
    )?;
    for (subject_id, zone) in zones {
        if let Some(tile) = index.get(&subject_id).and_then(|&i| subjects.get_mut(i)) {
            tile.zone_count += 1;
            if tile.zones.len() < MAP_VISIBLE_ZONES {
                tile.zones.push(zone);
            }
        }
    }
    let links = all(
        conn,
        "SELECT r.from_subject_id, r.to_subject_id, r.kind, r.inferred, r.rationale
         FROM subject_relations r
         JOIN subjects a ON a.id = r.from_subject_id AND a.archived_at IS NULL
         JOIN subjects b ON b.id = r.to_subject_id AND b.archived_at IS NULL",
        [],
        |row| {
            Ok(SubjectLink {
                from_id: row.get(0)?,
                to_id: row.get(1)?,
                kind: row.get(2)?,
                inferred: row.get(3)?,
                rationale: row.get(4)?,
            })
        },
    )?;
    Ok(MapView { subjects, links })
}
