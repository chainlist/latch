//! Level 3: the cards of one zone, composed by the UI into decisions,
//! mechanisms, open questions and so on, with the zone's visuals (spec 5.3).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::visual::{self, VisualView};
use super::{
    read_card, read_place, read_subject, CardSummary, Label, Place, SubjectBadge, CARD_COLUMNS, CARD_COLUMN_COUNT,
    CURRENT_VERSION, PLACE_COLUMNS, PRIMARY_PLACE, SUBJECT_COLUMNS,
};
use crate::db::all;
use crate::domain::VisualScope;
use crate::error::AppResult;
use crate::repo::found;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneView {
    pub subject: SubjectBadge,
    pub zone: ZoneHeader,
    /// Every zone of the subject, for moving sideways without going back up.
    pub siblings: Vec<Label>,
    pub visuals: Vec<VisualView>,
    pub cards: Vec<ZoneCard>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneHeader {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneCard {
    #[serde(flatten)]
    pub card: CardSummary,
    pub is_primary: bool,
    /// The card's canonical place, when this zone only shows a reference.
    pub home: Option<Place>,
}

pub fn get(conn: &Connection, zone_id: &str) -> AppResult<ZoneView> {
    let row = conn
        .query_row(
            &format!(
                "SELECT z.id, z.title, z.description, {SUBJECT_COLUMNS}
                 FROM zones z JOIN subjects s ON s.id = z.subject_id
                 WHERE z.id = ?1 AND z.archived_at IS NULL AND s.archived_at IS NULL"
            ),
            params![zone_id],
            |row| {
                let zone = ZoneHeader { id: row.get(0)?, title: row.get(1)?, description: row.get(2)? };
                Ok((zone, read_subject(row, 3)?))
            },
        )
        .optional()?;
    let (zone, subject) = found(row, || format!("zone {zone_id}"))?;
    let siblings = all(
        conn,
        "SELECT id, title FROM zones WHERE subject_id = ?1 AND archived_at IS NULL ORDER BY layout_slot",
        params![subject.id],
        |row| Ok(Label { id: row.get(0)?, title: row.get(1)? }),
    )?;
    let cards = all(
        conn,
        &format!(
            "SELECT {CARD_COLUMNS}, m.is_primary, {PLACE_COLUMNS}
             FROM memberships m JOIN cards c ON c.id = m.card_id {CURRENT_VERSION} {PRIMARY_PLACE}
             WHERE m.zone_id = ?1 ORDER BY m.layout_slot"
        ),
        params![zone_id],
        |row| {
            let is_primary: bool = row.get(CARD_COLUMN_COUNT)?;
            Ok(ZoneCard {
                card: read_card(row, 0)?,
                is_primary,
                home: if is_primary { None } else { Some(read_place(row, CARD_COLUMN_COUNT + 1)?) },
            })
        },
    )?;
    let visuals = visual::for_owner(conn, VisualScope::Zone, zone_id)?;
    Ok(ZoneView { subject, zone, siblings, visuals, cards })
}
