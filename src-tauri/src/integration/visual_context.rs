//! What the visuals step is told: the zones whose cards the run changed, in
//! the state the integration leaves them, with their cards (claims without
//! evidence: a visual cites cards, not excerpts), the relations between
//! those cards, their subjects with every zone's title, and the existing
//! visuals of those zones, subjects and cards, so the model revises an
//! overview rather than duplicating it.
//!
//! It is read inside the rehearsal of the integration (`Db::rehearse`),
//! whose new rows are rolled back: subjects, zones and cards the run creates
//! are named by the integration's temporary ids, which the final apply binds
//! again.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::context::{relations_between, visuals_of, ContextRelation, ContextVisual};
use crate::db::all;
use crate::domain::limits::{VISUAL_CONTEXT_CARDS_MAX, VISUAL_CONTEXT_ZONES_MAX};
use crate::domain::{CardType, EpistemicStatus, VisualScope};
use crate::error::AppResult;
use crate::repo::cards;

#[derive(Debug, Default, Serialize)]
pub struct AffectedMap {
    pub subjects: Vec<AffectedSubject>,
    pub zones: Vec<AffectedZone>,
    pub cards: Vec<AffectedCard>,
    pub relations: Vec<ContextRelation>,
    pub visuals: Vec<ContextVisual>,
}

#[derive(Debug, Serialize)]
pub struct AffectedSubject {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    /// Every zone of the subject, for subject overviews.
    pub zones: Vec<ZoneName>,
}

#[derive(Debug, Serialize)]
pub struct ZoneName {
    pub id: String,
    pub title: String,
}

/// A zone whose cards changed.
#[derive(Debug, Serialize)]
pub struct AffectedZone {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub description: Option<String>,
    pub card_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AffectedCard {
    pub id: String,
    pub primary_zone_id: String,
    pub card_type: CardType,
    pub title: String,
    pub summary: String,
    pub epistemic_status: EpistemicStatus,
    pub claims: Vec<ClaimText>,
}

#[derive(Debug, Serialize)]
pub struct ClaimText {
    pub text: String,
    pub epistemic_status: EpistemicStatus,
}

/// `changed_zones` are durable ids; `created` gives the temporary id of each
/// subject, zone and card the run creates.
pub fn build(conn: &Connection, changed_zones: &[String], created: &HashMap<String, String>) -> AppResult<AffectedMap> {
    let name = |id: &str| created.get(id).cloned().unwrap_or_else(|| id.to_string());
    let mut map = AffectedMap::default();
    let mut card_ids: Vec<String> = Vec::new();
    for zone_id in changed_zones.iter().take(VISUAL_CONTEXT_ZONES_MAX) {
        let Some((subject_id, title, description)) = zone(conn, zone_id)? else { continue };
        let mut shown = Vec::new();
        for card_id in zone_cards(conn, zone_id)? {
            if !card_ids.contains(&card_id) {
                if card_ids.len() >= VISUAL_CONTEXT_CARDS_MAX {
                    break;
                }
                card_ids.push(card_id.clone());
            }
            shown.push(name(&card_id));
        }
        if !map.subjects.iter().any(|s| s.id == name(&subject_id)) {
            map.subjects.push(subject(conn, &subject_id, &name)?);
        }
        map.zones.push(AffectedZone {
            id: name(zone_id),
            subject_id: name(&subject_id),
            title,
            description,
            card_ids: shown,
        });
    }
    for card_id in &card_ids {
        let Some(current) = cards::current(conn, card_id)? else { continue };
        let primary = cards::zones_of(conn, card_id)?.into_iter().next().unwrap_or_default();
        let content = current.content;
        map.cards.push(AffectedCard {
            id: name(card_id),
            primary_zone_id: name(&primary),
            card_type: current.card_type,
            title: content.title,
            summary: content.summary,
            epistemic_status: content.epistemic_status,
            claims: content
                .payload
                .claims
                .into_iter()
                .map(|claim| ClaimText { text: claim.text, epistemic_status: claim.epistemic_status })
                .collect(),
        });
    }
    let ids: Vec<&str> = card_ids.iter().map(String::as_str).collect();
    map.relations = relations_between(conn, &ids)?
        .into_iter()
        .map(|relation| ContextRelation {
            from_card_id: name(&relation.from_card_id),
            to_card_id: name(&relation.to_card_id),
            ..relation
        })
        .collect();
    // Only visuals that existed before the run: none is owned by a new entity.
    let zones = changed_zones.iter().take(VISUAL_CONTEXT_ZONES_MAX).map(|z| (VisualScope::Zone, z.as_str()));
    let subjects: Vec<String> = map.subjects.iter().map(|s| s.id.clone()).collect();
    let mut owners: Vec<(VisualScope, &str)> = zones.collect();
    owners.extend(subjects.iter().map(|s| (VisualScope::Subject, s.as_str())));
    owners.extend(ids.iter().map(|c| (VisualScope::Card, *c)));
    map.visuals = visuals_of(conn, owners)?;
    Ok(map)
}

fn zone(conn: &Connection, zone_id: &str) -> AppResult<Option<(String, String, Option<String>)>> {
    Ok(conn
        .query_row(
            "SELECT subject_id, title, description FROM zones WHERE id = ?1 AND archived_at IS NULL",
            params![zone_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?)
}

/// Cards shown in a zone, primary ones first, in their layout order.
fn zone_cards(conn: &Connection, zone_id: &str) -> AppResult<Vec<String>> {
    all(
        conn,
        "SELECT card_id FROM memberships WHERE zone_id = ?1 ORDER BY is_primary DESC, layout_slot",
        params![zone_id],
        |row| row.get(0),
    )
}

fn subject(conn: &Connection, subject_id: &str, name: &impl Fn(&str) -> String) -> AppResult<AffectedSubject> {
    let (title, description) =
        conn.query_row("SELECT title, description FROM subjects WHERE id = ?1", params![subject_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    let zones = all(
        conn,
        "SELECT id, title FROM zones WHERE subject_id = ?1 AND archived_at IS NULL ORDER BY layout_slot",
        params![subject_id],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )?;
    Ok(AffectedSubject {
        id: name(subject_id),
        title,
        description,
        zones: zones.into_iter().map(|(id, title)| ZoneName { id: name(&id), title }).collect(),
    })
}
