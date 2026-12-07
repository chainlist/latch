//! Read models: one module per screen, each returning exactly what that
//! screen shows. Nothing is cached; a view asks again when it opens.
//!
//! Shared row shapes (a card summary, a card's place) are defined once
//! here with the SQL fragments that select them.

pub mod card;
pub mod map;
pub mod navigation;
pub mod search;
pub mod source;
pub mod subject;
pub mod visual;
pub mod zone;

use rusqlite::Row;
use serde::Serialize;

use crate::domain::payload::CardPayload;
use crate::domain::{CardType, EpistemicStatus, LifecycleStatus};
use crate::repo::json_column;

/// A card's current state, as every list shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub revision: i64,
    pub title: String,
    pub summary: String,
    pub payload: CardPayload,
    pub epistemic_status: EpistemicStatus,
    pub lifecycle_status: LifecycleStatus,
    pub effective_date: Option<String>,
    pub evidence_count: i64,
    pub relation_count: i64,
}

/// Selects a [`CardSummary`] from `cards c` joined with [`CURRENT_VERSION`].
pub(crate) const CARD_COLUMNS: &str = "c.id, c.type, v.revision, v.title, v.summary, v.payload_json, \
     v.epistemic_status, v.lifecycle_status, v.effective_date, \
     (SELECT COUNT(*) FROM evidence e WHERE e.version_id = v.id), \
     (SELECT COUNT(*) FROM relations r WHERE r.from_card_id = c.id OR r.to_card_id = c.id)";
pub(crate) const CARD_COLUMN_COUNT: usize = 11;
pub(crate) const CURRENT_VERSION: &str = "JOIN card_versions v ON v.id = c.current_version_id";

pub(crate) fn read_card(row: &Row<'_>, first: usize) -> rusqlite::Result<CardSummary> {
    Ok(CardSummary {
        id: row.get(first)?,
        card_type: row.get(first + 1)?,
        revision: row.get(first + 2)?,
        title: row.get(first + 3)?,
        summary: row.get(first + 4)?,
        payload: json_column(row, first + 5)?,
        epistemic_status: row.get(first + 6)?,
        lifecycle_status: row.get(first + 7)?,
        effective_date: row.get(first + 8)?,
        evidence_count: row.get(first + 9)?,
        relation_count: row.get(first + 10)?,
    })
}

/// Where a card lives: a zone of a subject.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub subject_id: String,
    pub subject_title: String,
    pub color_key: String,
    pub zone_id: String,
    pub zone_title: String,
}

/// Selects a [`Place`] from zone `pz` and subject `ps`.
pub(crate) const PLACE_COLUMNS: &str = "ps.id, ps.title, ps.color_key, pz.id, pz.title";
/// Joins the primary place of card `c` as `pz` / `ps`.
pub(crate) const PRIMARY_PLACE: &str = "JOIN memberships pm ON pm.card_id = c.id AND pm.is_primary = 1 \
     JOIN zones pz ON pz.id = pm.zone_id JOIN subjects ps ON ps.id = pz.subject_id";

pub(crate) fn read_place(row: &Row<'_>, first: usize) -> rusqlite::Result<Place> {
    Ok(Place {
        subject_id: row.get(first)?,
        subject_title: row.get(first + 1)?,
        color_key: row.get(first + 2)?,
        zone_id: row.get(first + 3)?,
        zone_title: row.get(first + 4)?,
    })
}

/// A subject as a header or badge.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectBadge {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub color_key: String,
    /// Latest date of a source that supports this subject's current knowledge.
    pub last_source_date: Option<String>,
}

/// Selects a [`SubjectBadge`] from subjects `s`.
pub(crate) const SUBJECT_COLUMNS: &str = "s.id, s.title, s.description, s.color_key, \
     (SELECT MAX(COALESCE(src.event_date, substr(src.captured_at, 1, 10))) \
      FROM zones lz JOIN memberships lm ON lm.zone_id = lz.id \
      JOIN cards lc ON lc.id = lm.card_id \
      JOIN evidence le ON le.version_id = lc.current_version_id \
      JOIN sources src ON src.id = le.source_id \
      WHERE lz.subject_id = s.id)";

pub(crate) fn read_subject(row: &Row<'_>, first: usize) -> rusqlite::Result<SubjectBadge> {
    Ok(SubjectBadge {
        id: row.get(first)?,
        title: row.get(first + 1)?,
        description: row.get(first + 2)?,
        color_key: row.get(first + 3)?,
        last_source_date: row.get(first + 4)?,
    })
}

/// An id and a title: zone labels, sibling lists.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    pub id: String,
    pub title: String,
}
