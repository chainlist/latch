//! What the integration step is told about existing knowledge with a
//! capture (spec 6.1, `existing_knowledge` in the input contract): the
//! subject directory and every zone (they are few and anchor placement),
//! plus the cards the capture clearly restates, with their claims,
//! evidence, memberships and relations. Never the whole knowledge base:
//! everything sent is billed by a paid provider, so a capture on a new topic
//! sends no card. Visuals go to the visuals step instead (`visual_context`).
//!
//! Field names follow the output contract (snake_case), so the model reads
//! existing knowledge in the shape it writes it.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;

use crate::db::all;
use crate::domain::limits::{
    CONTEXT_CARDS_MAX, CONTEXT_MATCH_SHARE, CONTEXT_MATCH_WORDS, CONTEXT_QUOTE_MAX, CONTEXT_VISUALS_MAX,
};
use crate::domain::{CardType, EpistemicStatus, LifecycleStatus, RelationKind, VisualScope};
use crate::error::AppResult;
use crate::repo::{cards, evidence, json_column, search};

#[derive(Debug, Clone, Default, Serialize)]
pub struct ExistingKnowledge {
    pub subjects: Vec<ContextSubject>,
    pub zones: Vec<ContextZone>,
    pub cards: Vec<ContextCard>,
    /// The excerpts those cards' claims cite. Cite one by id to keep it.
    pub evidence: Vec<ContextEvidence>,
    pub relations: Vec<ContextRelation>,
    pub subject_relations: Vec<ContextSubjectRelation>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextSubject {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextZone {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextCard {
    pub id: String,
    pub revision: i64,
    pub primary_zone_id: String,
    pub secondary_zone_ids: Vec<String>,
    pub content: ContextCardContent,
}

/// A card's current revision in the shape of `card_content`.
#[derive(Debug, Clone, Serialize)]
pub struct ContextCardContent {
    pub card_type: CardType,
    pub title: String,
    pub summary: String,
    pub rationale: Option<String>,
    pub epistemic_status: EpistemicStatus,
    pub lifecycle_status: LifecycleStatus,
    pub effective_date: Option<String>,
    pub claims: Value,
    pub action: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextEvidence {
    pub id: String,
    pub source_id: String,
    /// The start of the excerpt: enough to recognize it.
    pub quote: String,
    pub timestamp: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextRelation {
    pub from_card_id: String,
    pub to_card_id: String,
    pub kind: RelationKind,
    pub inferred: bool,
    pub rationale: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextSubjectRelation {
    pub from_subject_id: String,
    pub to_subject_id: String,
    pub kind: RelationKind,
    pub inferred: bool,
    pub rationale: Option<String>,
}

/// A visual's current revision; `visual` has the shape of the contract's
/// `visual` (scope and owner included).
#[derive(Debug, Clone, Serialize)]
pub struct ContextVisual {
    pub id: String,
    pub revision: i64,
    pub visual: Value,
}

pub fn build(conn: &Connection, source_text: &str) -> AppResult<ExistingKnowledge> {
    let subjects = all(
        conn,
        "SELECT id, title, description FROM subjects WHERE archived_at IS NULL ORDER BY layout_slot",
        [],
        |row| Ok(ContextSubject { id: row.get(0)?, title: row.get(1)?, description: row.get(2)? }),
    )?;
    let zones = all(
        conn,
        "SELECT z.id, z.subject_id, z.title, z.description FROM zones z JOIN subjects s ON s.id = z.subject_id
         WHERE z.archived_at IS NULL AND s.archived_at IS NULL ORDER BY s.layout_slot, z.layout_slot",
        [],
        |row| {
            Ok(ContextZone { id: row.get(0)?, subject_id: row.get(1)?, title: row.get(2)?, description: row.get(3)? })
        },
    )?;
    let mut knowledge = ExistingKnowledge { subjects, zones, ..Default::default() };
    for card_id in candidate_cards(conn, source_text)? {
        add_card(conn, &mut knowledge, &card_id)?;
    }
    let card_ids: Vec<&str> = knowledge.cards.iter().map(|card| card.id.as_str()).collect();
    knowledge.relations = relations_between(conn, &card_ids)?;
    knowledge.subject_relations = all(
        conn,
        "SELECT from_subject_id, to_subject_id, kind, inferred, rationale FROM subject_relations",
        [],
        |row| {
            Ok(ContextSubjectRelation {
                from_subject_id: row.get(0)?,
                to_subject_id: row.get(1)?,
                kind: row.get(2)?,
                inferred: row.get(3)?,
                rationale: row.get(4)?,
            })
        },
    )?;
    Ok(knowledge)
}

/// Ids of the cards the source clearly restates, most clearly first.
///
/// A card qualifies when the source names it (its title, two words or
/// more, appears word for word), or when the source contains at least
/// `CONTEXT_MATCH_WORDS` of its meaningful words and those words carry at
/// least `CONTEXT_MATCH_SHARE` of the card's words, each weighted by its
/// rarity among the cards (inverse document frequency). Words many cards
/// use weigh little, so sharing a few common words is not enough.
fn candidate_cards(conn: &Connection, source_text: &str) -> AppResult<Vec<String>> {
    let cards = all(
        conn,
        "SELECT si.ref_id, si.title, si.body FROM search_index si JOIN cards c ON c.id = si.ref_id WHERE si.kind = ?1",
        params![search::CARD],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok(clear_matches(source_text, &cards))
}

/// The ids of `cards` (id, title, body) that `source` clearly restates (see
/// `candidate_cards`).
fn clear_matches(source: &str, cards: &[(String, String, String)]) -> Vec<String> {
    let source_words = meaningful_words(source);
    let sequence = lowercase_words(source);
    let mut starts: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, word) in sequence.iter().enumerate() {
        starts.entry(word).or_default().push(index);
    }
    let names = |title: &str| {
        let title = lowercase_words(title);
        title.len() >= 2
            && starts.get(title[0].as_str()).is_some_and(|starts| {
                starts.iter().any(|&start| sequence.get(start..start + title.len()) == Some(&title[..]))
            })
    };

    let card_words: Vec<BTreeSet<String>> =
        cards.iter().map(|(_, title, body)| meaningful_words(&format!("{title}\n{body}"))).collect();
    let mut cards_with: HashMap<&str, usize> = HashMap::new();
    for word in card_words.iter().flatten() {
        *cards_with.entry(word).or_default() += 1;
    }
    let weight = |word: &str| (1.0 + cards.len() as f64 / cards_with[word] as f64).ln();

    let mut matches: Vec<(bool, f64, f64, &str)> = cards
        .iter()
        .zip(&card_words)
        .filter_map(|((id, title, _), words)| {
            let shared: Vec<&String> = words.iter().filter(|word| source_words.contains(*word)).collect();
            let found: f64 = shared.iter().map(|word| weight(word)).sum();
            let share = found / words.iter().map(|word| weight(word)).sum::<f64>().max(f64::MIN_POSITIVE);
            let named = names(title);
            let restated = shared.len() >= CONTEXT_MATCH_WORDS && share >= CONTEXT_MATCH_SHARE;
            (named || restated).then_some((named, share, found, id.as_str()))
        })
        .collect();
    matches
        .sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(b.2.total_cmp(&a.2)).then_with(|| a.3.cmp(b.3)));
    matches.into_iter().take(CONTEXT_CARDS_MAX).map(|(.., id)| id.to_string()).collect()
}

fn add_card(conn: &Connection, knowledge: &mut ExistingKnowledge, card_id: &str) -> AppResult<()> {
    let Some(current) = cards::current(conn, card_id)? else { return Ok(()) };
    let zones: Vec<(String, bool)> = all(
        conn,
        "SELECT zone_id, is_primary FROM memberships WHERE card_id = ?1 ORDER BY is_primary DESC, layout_slot",
        params![card_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let Some(primary) = zones.iter().find(|(_, primary)| *primary).map(|(id, _)| id.clone()) else { return Ok(()) };
    for (id, excerpt) in evidence::of_version(conn, &current.version_id)? {
        knowledge.evidence.push(ContextEvidence {
            id,
            source_id: excerpt.source_id,
            quote: shorten(&excerpt.excerpt, CONTEXT_QUOTE_MAX),
            timestamp: excerpt.timestamp_label,
            url: excerpt.locator_url,
        });
    }
    let content = current.content;
    knowledge.cards.push(ContextCard {
        id: card_id.to_string(),
        revision: current.revision,
        primary_zone_id: primary,
        secondary_zone_ids: zones.into_iter().filter(|(_, primary)| !primary).map(|(id, _)| id).collect(),
        content: ContextCardContent {
            card_type: current.card_type,
            title: content.title,
            summary: content.summary,
            rationale: content.payload.rationale,
            epistemic_status: content.epistemic_status,
            lifecycle_status: content.lifecycle_status,
            effective_date: content.effective_date,
            claims: snake_case_keys(serde_json::to_value(&content.payload.claims)?),
            action: snake_case_keys(serde_json::to_value(&content.payload.action)?),
        },
    });
    Ok(())
}

/// Relations whose two ends are both among `cards`.
pub(super) fn relations_between(conn: &Connection, cards: &[&str]) -> AppResult<Vec<ContextRelation>> {
    let ids: HashSet<&str> = cards.iter().copied().collect();
    let mut relations = Vec::new();
    for card in cards {
        let outgoing = all(
            conn,
            "SELECT from_card_id, to_card_id, kind, inferred, rationale FROM relations WHERE from_card_id = ?1",
            params![card],
            |row| {
                Ok(ContextRelation {
                    from_card_id: row.get(0)?,
                    to_card_id: row.get(1)?,
                    kind: row.get(2)?,
                    inferred: row.get(3)?,
                    rationale: row.get(4)?,
                })
            },
        )?;
        relations.extend(outgoing.into_iter().filter(|r| ids.contains(r.to_card_id.as_str())));
    }
    Ok(relations)
}

/// The current visuals of `owners`, in that order, each owner once, up to
/// `CONTEXT_VISUALS_MAX`.
pub(super) fn visuals_of(conn: &Connection, mut owners: Vec<(VisualScope, &str)>) -> AppResult<Vec<ContextVisual>> {
    let mut seen = HashSet::new();
    owners.retain(|owner| seen.insert(*owner));

    let mut visuals = Vec::new();
    for (scope, owner_id) in owners {
        let found = all(
            conn,
            "SELECT w.id, v.revision, v.content_json FROM visuals w
             JOIN visual_versions v ON v.id = w.current_version_id
             WHERE w.scope = ?1 AND w.owner_id = ?2 ORDER BY w.created_at",
            params![scope, owner_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, json_column::<Value>(row, 2)?)),
        )?;
        for (id, revision, content) in found {
            if visuals.len() >= CONTEXT_VISUALS_MAX {
                return Ok(visuals);
            }
            let mut visual = snake_case_keys(content);
            if let Value::Object(fields) = &mut visual {
                fields.insert("scope".into(), Value::String(scope.as_str().into()));
                fields.insert("owner_id".into(), Value::String(owner_id.into()));
            }
            visuals.push(ContextVisual { id, revision, visual });
        }
    }
    Ok(visuals)
}

/// Rewrites object keys from the stored camelCase to the contract's
/// snake_case. Only keys change: values (titles, quotes) are left as they are.
pub(super) fn snake_case_keys(value: Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| {
                    let mut snake = String::with_capacity(key.len() + 4);
                    for c in key.chars() {
                        if c.is_ascii_uppercase() {
                            snake.push('_');
                        }
                        snake.push(c.to_ascii_lowercase());
                    }
                    (snake, snake_case_keys(value))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(snake_case_keys).collect()),
        other => other,
    }
}

/// The first `max` characters of `text`, marked when cut.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max).collect();
    short.push_str("...");
    short
}

/// Common words of four letters or more that say nothing about a topic.
/// Sorted, for `binary_search`.
const STOP_WORDS: &[&str] = &[
    "able",
    "about",
    "after",
    "again",
    "already",
    "also",
    "always",
    "another",
    "around",
    "back",
    "because",
    "been",
    "before",
    "being",
    "between",
    "both",
    "could",
    "does",
    "doing",
    "done",
    "during",
    "each",
    "either",
    "even",
    "ever",
    "every",
    "first",
    "from",
    "have",
    "here",
    "into",
    "just",
    "less",
    "like",
    "made",
    "make",
    "many",
    "maybe",
    "might",
    "more",
    "most",
    "much",
    "must",
    "need",
    "needs",
    "next",
    "once",
    "only",
    "open",
    "other",
    "over",
    "question",
    "rather",
    "really",
    "same",
    "should",
    "since",
    "some",
    "something",
    "still",
    "such",
    "sure",
    "than",
    "that",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "though",
    "through",
    "together",
    "under",
    "until",
    "upon",
    "very",
    "well",
    "were",
    "what",
    "when",
    "where",
    "whether",
    "which",
    "while",
    "will",
    "with",
    "within",
    "without",
    "would",
    "your",
];

/// The distinct words of `text` that can say what it is about: lowercase,
/// four letters or more, not a stop word.
fn meaningful_words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 4)
        .map(str::to_lowercase)
        .filter(|word| STOP_WORDS.binary_search(&word.as_str()).is_err())
        .collect()
}

/// Every word of `text`, lowercase and in order: to find a title word for word.
fn lowercase_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn meaningful_words_skip_noise() {
        let found = meaningful_words("Deal service: the Deal Service owns deal updates. With that, done.");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), vec!["deal", "owns", "service", "updates"]);
        assert!(STOP_WORDS.windows(2).all(|pair| pair[0] < pair[1]), "sorted, for binary_search");
    }

    fn card(id: &str, title: &str, body: &str) -> (String, String, String) {
        (id.into(), title.into(), body.into())
    }

    #[test]
    fn only_cards_the_source_restates_or_names_are_candidates() {
        let cards = [
            card("restated", "Domain list stays in RTB core", "The domain list is kept inside the RTB core."),
            card("common", "Team review plan", "The team reviews the delivery plan every quarter with product owners."),
            card("unrelated", "Hyperlink color", "Links use the brand blue in every product."),
            card(
                "named",
                "Extraction plan",
                "Move deal logic out of the core in four steps, one endpoint family at a time, with curation owning \
                 the service and the gateway routing requests.",
            ),
        ];
        let source = "Review: the domain list is kept in the RTB core for the first step. Team plan follows.";
        assert_eq!(clear_matches(source, &cards), vec!["restated"]);
        // Named by its title: sent first, though it shares little else.
        let named = "The extraction plan was redrawn. The domain list is kept in the RTB core.";
        assert_eq!(clear_matches(named, &cards), vec!["named", "restated"]);
        // A capture on a new topic sharing a few common words sends nothing.
        let elsewhere = "Quarterly offsite: the team will plan travel and review the budget.";
        assert!(clear_matches(elsewhere, &cards).is_empty());
    }

    #[test]
    fn stored_keys_become_contract_keys() {
        let stored = json!({"knowledgeRefs": ["a"], "nodes": [{"nodeIds": [], "label": "keepCase"}]});
        let wire = json!({"knowledge_refs": ["a"], "nodes": [{"node_ids": [], "label": "keepCase"}]});
        assert_eq!(snake_case_keys(stored), wire);
    }

    #[test]
    fn long_excerpts_are_shortened() {
        assert_eq!(shorten("abcdef", 3), "abc...");
        assert_eq!(shorten("abc", 3), "abc");
    }
}
