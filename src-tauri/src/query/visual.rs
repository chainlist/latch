//! Visuals as the screens draw them: the current revision of each visual a
//! subject, zone or card owns, with the cards it refers to resolved to
//! titles and places. The renderer owns layout and interaction.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{CURRENT_VERSION, PRIMARY_PLACE};
use crate::db::all;
use crate::domain::visual::VisualContent;
use crate::domain::{CardType, EpistemicStatus, VisualScope};
use crate::error::AppResult;
use crate::repo::json_column;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualView {
    pub id: String,
    pub revision: i64,
    pub scope: VisualScope,
    #[serde(flatten)]
    pub content: VisualContent,
    /// The cards it refers to that still exist, in reference order.
    pub cards: Vec<VisualCard>,
}

/// A card a visual refers to: enough to label it and open it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualCard {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub title: String,
    pub epistemic_status: EpistemicStatus,
    pub zone_id: String,
    pub subject_id: String,
}

/// Every visual of one owner, oldest first: the first is its overview.
pub fn for_owner(conn: &Connection, scope: VisualScope, owner_id: &str) -> AppResult<Vec<VisualView>> {
    let visuals = all(
        conn,
        "SELECT w.id, v.revision, v.content_json FROM visuals w
         JOIN visual_versions v ON v.id = w.current_version_id
         WHERE w.scope = ?1 AND w.owner_id = ?2 ORDER BY w.created_at, w.rowid",
        params![scope, owner_id],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, json_column::<VisualContent>(row, 2)?)),
    )?;
    visuals
        .into_iter()
        .map(|(id, revision, content)| {
            let cards = cards(conn, &content.knowledge_refs)?;
            Ok(VisualView { id, revision, scope, content, cards })
        })
        .collect()
}

fn cards(conn: &Connection, ids: &[String]) -> AppResult<Vec<VisualCard>> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT c.id, c.type, v.title, v.epistemic_status, pz.id, ps.id
         FROM cards c {CURRENT_VERSION} {PRIMARY_PLACE} WHERE c.id = ?1"
    ))?;
    let mut cards = Vec::with_capacity(ids.len());
    for id in ids {
        let card = statement
            .query_row(params![id], |row| {
                Ok(VisualCard {
                    id: row.get(0)?,
                    card_type: row.get(1)?,
                    title: row.get(2)?,
                    epistemic_status: row.get(3)?,
                    zone_id: row.get(4)?,
                    subject_id: row.get(5)?,
                })
            })
            .optional()?;
        cards.extend(card);
    }
    Ok(cards)
}
