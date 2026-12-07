//! The bounded context sent to the extraction provider with a capture
//! (spec 6.1): every subject and zone (they are few and they anchor
//! categorization), plus the existing cards most likely to be restated or
//! updated. Never the whole knowledge base.

use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::domain::limits::{CONTEXT_CARDS_MAX, CONTEXT_KEYWORDS_MAX};
use crate::domain::{CardType, EpistemicStatus};
use crate::error::AppResult;
use crate::repo::search;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateContext {
    pub subjects: Vec<ContextSubject>,
    pub zones: Vec<ContextZone>,
    pub cards: Vec<ContextCard>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextSubject {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextZone {
    pub id: String,
    pub subject_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCard {
    pub id: String,
    #[serde(rename = "type")]
    pub card_type: CardType,
    pub revision: i64,
    pub title: String,
    pub summary: String,
    pub epistemic_status: EpistemicStatus,
    pub zone_id: String,
}

pub fn build(conn: &Connection, source_text: &str) -> AppResult<CandidateContext> {
    let subjects = conn
        .prepare("SELECT id, title, description FROM subjects WHERE archived_at IS NULL ORDER BY layout_slot")?
        .query_map([], |row| Ok(ContextSubject { id: row.get(0)?, title: row.get(1)?, description: row.get(2)? }))?
        .collect::<Result<_, _>>()?;
    let zones = conn
        .prepare(
            "SELECT z.id, z.subject_id, z.title FROM zones z JOIN subjects s ON s.id = z.subject_id
             WHERE z.archived_at IS NULL AND s.archived_at IS NULL ORDER BY s.layout_slot, z.layout_slot",
        )?
        .query_map([], |row| Ok(ContextZone { id: row.get(0)?, subject_id: row.get(1)?, title: row.get(2)? }))?
        .collect::<Result<_, _>>()?;
    Ok(CandidateContext { subjects, zones, cards: candidate_cards(conn, source_text)? })
}

fn candidate_cards(conn: &Connection, source_text: &str) -> AppResult<Vec<ContextCard>> {
    let Some(expression) = search::any_of(&keywords(source_text, CONTEXT_KEYWORDS_MAX)) else {
        return Ok(Vec::new());
    };
    let mut statement = conn.prepare(
        "SELECT c.id, c.type, v.revision, v.title, v.summary, v.epistemic_status, m.zone_id
         FROM search_index si
         JOIN cards c ON c.id = si.ref_id
         JOIN card_versions v ON v.id = c.current_version_id
         JOIN memberships m ON m.card_id = c.id AND m.is_primary = 1
         WHERE search_index MATCH ?1 AND si.kind = ?2
         ORDER BY bm25(search_index, 0.0, 0.0, 4.0, 1.0)
         LIMIT ?3",
    )?;
    let cards = statement
        .query_map(params![expression, search::CARD, CONTEXT_CARDS_MAX], |row| {
            Ok(ContextCard {
                id: row.get(0)?,
                card_type: row.get(1)?,
                revision: row.get(2)?,
                title: row.get(3)?,
                summary: row.get(4)?,
                epistemic_status: row.get(5)?,
                zone_id: row.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(cards)
}

const STOP_WORDS: &[&str] = &[
    "about", "after", "also", "been", "before", "being", "between", "both", "could", "does", "each", "from", "have",
    "into", "just", "more", "most", "only", "other", "over", "same", "should", "some", "such", "than", "that", "their",
    "them", "then", "there", "these", "they", "this", "those", "through", "under", "until", "very", "what", "when",
    "where", "which", "while", "will", "with", "would", "your",
];

/// The source's most frequent meaningful words, most frequent first.
fn keywords(text: &str, limit: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if word.chars().count() >= 4 && !STOP_WORDS.contains(&word.as_str()) {
            *counts.entry(word).or_default() += 1;
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(limit).map(|(word, _)| word).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keywords_rank_by_frequency_and_skip_noise() {
        let words = keywords("Deal service: the deal service owns deal updates. With that, done.", 3);
        assert_eq!(words, vec!["deal", "service", "done"]);
    }
}
