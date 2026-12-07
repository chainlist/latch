//! Level 4: one card in focus, with its places, the evidence its claims cite,
//! its links and its visuals (spec 5.4). History is a separate read, made
//! only when it is opened.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::visual::{self, VisualView};
use super::{
    read_card, read_place, CardSummary, Place, CARD_COLUMNS, CARD_COLUMN_COUNT, CURRENT_VERSION, PLACE_COLUMNS,
    PRIMARY_PLACE,
};
use crate::db::all;
use crate::domain::{CardType, EpistemicStatus, LifecycleStatus, RelationKind, VisualScope};
use crate::error::AppResult;
use crate::repo::evidence::NewEvidence;
use crate::repo::{found, json_column};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDetail {
    #[serde(flatten)]
    pub card: CardSummary,
    pub home: Place,
    /// Secondary places that show this same card.
    pub also_in: Vec<Place>,
    /// The excerpts of the current revision; claims cite them by id.
    pub evidence: Vec<EvidenceView>,
    pub related: Vec<RelatedCard>,
    pub visuals: Vec<VisualView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceView {
    pub id: String,
    pub source_id: String,
    pub source_title: Option<String>,
    pub source_date: String,
    pub excerpt: String,
    pub locator_url: Option<String>,
    pub timestamp_label: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedCard {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub title: String,
    pub epistemic_status: EpistemicStatus,
    pub kind: RelationKind,
    /// True when the focused card is the relation's source.
    pub outgoing: bool,
    pub inferred: bool,
    pub rationale: Option<String>,
    /// The excerpts that state the link, when the source states it.
    pub excerpts: Vec<String>,
    pub home: Place,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub revision: i64,
    pub title: String,
    pub summary: String,
    pub epistemic_status: EpistemicStatus,
    pub lifecycle_status: LifecycleStatus,
    pub effective_date: Option<String>,
    pub reason: Option<String>,
    pub created_at: String,
    pub is_current: bool,
    pub evidence_count: i64,
}

pub fn get(conn: &Connection, id: &str) -> AppResult<CardDetail> {
    let row = conn
        .query_row(
            &format!(
                "SELECT {CARD_COLUMNS}, {PLACE_COLUMNS} FROM cards c {CURRENT_VERSION} {PRIMARY_PLACE} WHERE c.id = ?1"
            ),
            params![id],
            |row| Ok((read_card(row, 0)?, read_place(row, CARD_COLUMN_COUNT)?)),
        )
        .optional()?;
    let (card, home) = found(row, || format!("card {id}"))?;
    let also_in = all(
        conn,
        &format!(
            "SELECT {PLACE_COLUMNS} FROM memberships pm
             JOIN zones pz ON pz.id = pm.zone_id JOIN subjects ps ON ps.id = pz.subject_id
             WHERE pm.card_id = ?1 AND pm.is_primary = 0 ORDER BY ps.layout_slot, pz.layout_slot"
        ),
        params![id],
        |row| read_place(row, 0),
    )?;
    Ok(CardDetail {
        evidence: evidence(conn, id)?,
        related: related(conn, id)?,
        visuals: visual::for_owner(conn, VisualScope::Card, id)?,
        card,
        home,
        also_in,
    })
}

fn evidence(conn: &Connection, card_id: &str) -> AppResult<Vec<EvidenceView>> {
    all(
        conn,
        "SELECT e.id, e.source_id, s.title, COALESCE(s.event_date, substr(s.captured_at, 1, 10)) AS day,
                e.excerpt, e.locator_url, e.timestamp_label
         FROM evidence e JOIN sources s ON s.id = e.source_id
         WHERE e.version_id = (SELECT current_version_id FROM cards WHERE id = ?1)
         ORDER BY day, s.captured_at, e.start_offset",
        params![card_id],
        |row| {
            Ok(EvidenceView {
                id: row.get(0)?,
                source_id: row.get(1)?,
                source_title: row.get(2)?,
                source_date: row.get(3)?,
                excerpt: row.get(4)?,
                locator_url: row.get(5)?,
                timestamp_label: row.get(6)?,
            })
        },
    )
}

fn related(conn: &Connection, card_id: &str) -> AppResult<Vec<RelatedCard>> {
    // Both directions share one projection: the other card and its place.
    let side = |other: &str, this: &str, outgoing: u8| {
        format!(
            "SELECT r.kind, r.inferred, r.rationale, {outgoing}, c.id, c.type, v.title, v.epistemic_status,
                    r.evidence_json, {PLACE_COLUMNS}
             FROM relations r JOIN cards c ON c.id = r.{other} {CURRENT_VERSION} {PRIMARY_PLACE}
             WHERE r.{this} = ?1"
        )
    };
    let sql = format!("{} UNION ALL {}", side("to_card_id", "from_card_id", 1), side("from_card_id", "to_card_id", 0));
    all(conn, &sql, params![card_id], |row| {
        Ok(RelatedCard {
            kind: row.get(0)?,
            inferred: row.get(1)?,
            rationale: row.get(2)?,
            outgoing: row.get(3)?,
            id: row.get(4)?,
            card_type: row.get(5)?,
            title: row.get(6)?,
            epistemic_status: row.get(7)?,
            excerpts: json_column::<Vec<NewEvidence>>(row, 8)?.into_iter().map(|e| e.excerpt).collect(),
            home: read_place(row, 9)?,
        })
    })
    .map(|mut cards| {
        cards.sort_by(|a, b| a.kind.as_str().cmp(b.kind.as_str()).then_with(|| a.title.cmp(&b.title)));
        cards
    })
}

pub fn history(conn: &Connection, card_id: &str) -> AppResult<Vec<VersionView>> {
    all(
        conn,
        "SELECT v.revision, v.title, v.summary, v.epistemic_status, v.lifecycle_status, v.effective_date, v.reason,
                v.created_at, v.id = c.current_version_id,
                (SELECT COUNT(*) FROM evidence e WHERE e.version_id = v.id)
         FROM card_versions v JOIN cards c ON c.id = v.card_id
         WHERE v.card_id = ?1 ORDER BY v.revision DESC",
        params![card_id],
        |row| {
            Ok(VersionView {
                revision: row.get(0)?,
                title: row.get(1)?,
                summary: row.get(2)?,
                epistemic_status: row.get(3)?,
                lifecycle_status: row.get(4)?,
                effective_date: row.get(5)?,
                reason: row.get(6)?,
                created_at: row.get(7)?,
                is_current: row.get(8)?,
                evidence_count: row.get(9)?,
            })
        },
    )
}
