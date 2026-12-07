//! One-time upgrade of knowledge written under the first provider contract.
//!
//! Version 1 cards kept typed fields (value, scope, owner, alternatives...)
//! and attached evidence to a revision as a whole; a diagram lived in a
//! mechanism card, and a subject named one such card as its overview.
//! Version 2 cards state claims that each cite their own excerpts, and
//! diagrams are visuals owned by a card or a subject.
//!
//! Every revision is rewritten in place, history included, so no revision is
//! invented and no claim is lost: each former field becomes a claim citing
//! the revision's evidence, and each alternative a claim citing the excerpts
//! that supported it. The current revision's diagram becomes a card visual,
//! copied to its subject when it was the overview. Running it again changes
//! nothing.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::db::{all, Db};
use crate::domain::limits::CLAIMS_MAX;
use crate::domain::payload::{ActionDetails, CardPayload, Claim};
use crate::domain::visual::{VisualContent, VisualDatum, VisualEdge, VisualNode};
use crate::domain::{ActionStatus, CardType, EpistemicStatus, VisualScope, VisualState, VisualType};
use crate::error::AppResult;
use crate::repo::{cards, search, visuals};

/// What one upgrade changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Upgraded {
    pub revisions: usize,
    pub visuals: usize,
}

pub fn upgrade(db: &Db) -> AppResult<Upgraded> {
    db.write(|tx| upgrade_in(tx))
}

fn upgrade_in(conn: &Connection) -> AppResult<Upgraded> {
    let mut upgraded = Upgraded::default();
    // A version 2 payload always states at least one claim.
    let legacy: Vec<String> =
        all(conn, "SELECT id FROM card_versions WHERE instr(payload_json, '\"claims\":[{') = 0", [], |row| row.get(0))?;
    let mut touched = BTreeSet::new();
    for version_id in legacy {
        let revision = Revision::read(conn, &version_id)?;
        let payload = revision.payload(conn, &version_id)?;
        conn.execute(
            "UPDATE card_versions SET payload_json = ?2 WHERE id = ?1",
            params![version_id, serde_json::to_string(&payload)?],
        )?;
        upgraded.revisions += 1;
        if revision.current {
            if let Some(content) = revision.visual(conn)? {
                upgraded.visuals += usize::from(add_visual(conn, VisualScope::Card, &revision.card_id, &content)?);
            }
            touched.insert(revision.card_id);
        }
    }
    let overviews: Vec<(String, String)> =
        all(conn, "SELECT id, overview_card_id FROM subjects WHERE overview_card_id IS NOT NULL", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    for (subject_id, card_id) in overviews {
        let first: Option<String> = conn
            .query_row(
                "SELECT id FROM visuals WHERE scope = ?1 AND owner_id = ?2 ORDER BY created_at, rowid LIMIT 1",
                params![VisualScope::Card, card_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(visual) = first.map(|id| visuals::current(conn, &id)).transpose()?.flatten() {
            upgraded.visuals += usize::from(add_visual(conn, VisualScope::Subject, &subject_id, &visual.content)?);
        }
        conn.execute("UPDATE subjects SET overview_card_id = NULL WHERE id = ?1", params![subject_id])?;
    }
    for card_id in touched {
        search::index_card(conn, &card_id)?;
    }
    Ok(upgraded)
}

/// Adds a visual unless its owner already has the same one; true when added.
fn add_visual(conn: &Connection, scope: VisualScope, owner_id: &str, content: &VisualContent) -> AppResult<bool> {
    if visuals::find_equivalent(conn, scope, owner_id, content.visual_type, &content.title)?.is_some() {
        return Ok(false);
    }
    visuals::insert(conn, scope, owner_id, content, Some("Upgraded from a version 1 diagram"), None)?;
    Ok(true)
}

/// A version 1 revision, its payload read leniently.
struct Revision {
    card_id: String,
    card_type: CardType,
    title: String,
    summary: String,
    status: EpistemicStatus,
    current: bool,
    payload: Value,
}

impl Revision {
    fn read(conn: &Connection, version_id: &str) -> AppResult<Revision> {
        Ok(conn.query_row(
            "SELECT v.card_id, c.type, v.title, v.summary, v.epistemic_status, v.id = c.current_version_id,
                    v.payload_json
             FROM card_versions v JOIN cards c ON c.id = v.card_id WHERE v.id = ?1",
            params![version_id],
            |row| {
                Ok(Revision {
                    card_id: row.get(0)?,
                    card_type: row.get(1)?,
                    title: row.get(2)?,
                    summary: row.get(3)?,
                    status: row.get(4)?,
                    current: row.get(5)?,
                    payload: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or(Value::Null),
                })
            },
        )?)
    }

    fn field(&self, name: &str) -> Option<String> {
        text(&self.payload[name])
    }

    fn payload(&self, conn: &Connection, version_id: &str) -> AppResult<CardPayload> {
        // Version 1 tied an excerpt to an alternative through `supports`.
        let evidence: Vec<(String, Option<String>)> = all(
            conn,
            "SELECT id, supports FROM evidence WHERE version_id = ?1 ORDER BY start_offset",
            params![version_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let every: Vec<String> = evidence.iter().map(|(id, _)| id.clone()).collect();
        // The sides of a dispute are each reported; the card stays disputed.
        let status = if self.status == EpistemicStatus::Disputed { EpistemicStatus::Reported } else { self.status };
        let claim = |text: String, evidence_ids: Vec<String>| Claim { text, epistemic_status: status, evidence_ids };

        let mut claims = Vec::new();
        let alternatives = self.payload["alternatives"].as_array().map(Vec::as_slice).unwrap_or_default();
        for alternative in alternatives {
            let Some(label) = text(&alternative["label"]) else { continue };
            let key = text(&alternative["key"]);
            let supported: Vec<String> =
                evidence.iter().filter(|(_, supports)| *supports == key).map(|(id, _)| id.clone()).collect();
            let statement = match text(&alternative["detail"]) {
                Some(detail) => format!("{label}: {detail}"),
                None => label,
            };
            claims.push(claim(statement, if supported.is_empty() { every.clone() } else { supported }));
        }
        let unattached: Vec<String> =
            evidence.iter().filter(|(_, supports)| supports.is_none()).map(|(id, _)| id.clone()).collect();
        if alternatives.is_empty() {
            claims.push(claim(self.summary.clone(), every.clone()));
        } else if !unattached.is_empty() {
            claims.push(claim(self.summary.clone(), unattached));
        }
        let value = self.field("value").map(|value| match self.field("unit") {
            Some(unit) if unit == "%" => format!("{value}%"),
            Some(unit) => format!("{value} {unit}"),
            None => value,
        });
        let fields = [
            ("Value", value),
            ("Scope", self.field("scope")),
            ("Impact", self.field("impact")),
            ("Mitigation", self.field("mitigation")),
            ("Link", self.field("url")),
        ];
        for (name, value) in fields {
            if let Some(value) = value {
                claims.push(claim(format!("{name}: {value}"), every.clone()));
            }
        }
        claims.truncate(CLAIMS_MAX);

        let owner = self.field("owner");
        let due_date = self.field("dueDate");
        let action =
            (self.card_type == CardType::Action || owner.is_some() || due_date.is_some()).then(|| ActionDetails {
                assignees: owner.into_iter().collect(),
                due_date,
                due_date_text: None,
                status: parse(&self.payload["actionStatus"]).unwrap_or(ActionStatus::Unknown),
            });
        Ok(CardPayload { rationale: self.field("rationale"), claims, action })
    }

    /// The diagram as a visual, when it still makes a valid one.
    fn visual(&self, conn: &Connection) -> AppResult<Option<VisualContent>> {
        let diagram = &self.payload["diagram"];
        let Some(visual_type) = parse::<VisualType>(&diagram["kind"]) else { return Ok(None) };
        let items = |name: &str| diagram[name].as_array().cloned().unwrap_or_default();
        let mut content = VisualContent {
            title: text(&diagram["title"]).unwrap_or_else(|| self.title.clone()),
            visual_type,
            state: VisualState::Unspecified,
            conceptual: false,
            knowledge_refs: vec![self.card_id.clone()],
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
            data: Vec::new(),
        };
        let datum = |label: String| VisualDatum {
            label,
            series: None,
            value: None,
            unit: None,
            date: None,
            text: None,
            knowledge_refs: Vec::new(),
        };
        match visual_type {
            VisualType::Flow | VisualType::Hierarchy => {
                for node in items("nodes") {
                    let (Some(id), Some(label)) = (text(&node["id"]), text(&node["label"])) else { continue };
                    let knowledge_refs = match text(&node["cardRef"]) {
                        Some(card) if cards::card_exists(conn, &card)? => vec![card],
                        _ => Vec::new(),
                    };
                    content.nodes.push(VisualNode { id, label, knowledge_refs });
                }
                for edge in items("edges") {
                    let (Some(source), Some(target)) = (text(&edge["from"]), text(&edge["to"])) else { continue };
                    let label = text(&edge["label"]);
                    let known = |id: &str| content.nodes.iter().any(|n| n.id == id);
                    let repeated =
                        content.edges.iter().any(|e| e.source == source && e.target == target && e.label == label);
                    if source != target && known(&source) && known(&target) && !repeated {
                        let inferred = edge["inferred"].as_bool().unwrap_or(false);
                        let knowledge_refs = Vec::new();
                        content.edges.push(VisualEdge {
                            source,
                            target,
                            label,
                            directed: true,
                            inferred,
                            knowledge_refs,
                        });
                    }
                }
            }
            VisualType::Comparison => {
                let columns: Vec<Option<String>> = items("columns").iter().map(text).collect();
                for row in items("rows") {
                    let Some(label) = text(&row["label"]) else { continue };
                    for (index, value) in items_of(&row["values"]).iter().enumerate() {
                        let series = columns.get(index).cloned().flatten();
                        content.data.push(VisualDatum { series, text: text(value), ..datum(label.clone()) });
                    }
                }
            }
            VisualType::Metric => {
                for metric in items("metrics") {
                    let Some(label) = text(&metric["label"]) else { continue };
                    let value = metric["value"].as_f64();
                    let out_of = metric["max"].as_f64().map(|max| format!("Out of {max}"));
                    content.data.push(VisualDatum { value, unit: text(&metric["unit"]), text: out_of, ..datum(label) });
                }
            }
            VisualType::Timeline => {
                for event in items("events") {
                    let Some(label) = text(&event["label"]) else { continue };
                    let (date, detail) = (text(&event["date"]), text(&event["detail"]));
                    content.data.push(VisualDatum { date, text: detail, ..datum(label) });
                }
            }
            VisualType::Architecture | VisualType::StateMachine => return Ok(None),
        }
        content.resolve_refs(|reference| Ok(reference.to_string()))?;
        Ok(content.validate().is_ok().then_some(content))
    }
}

/// A non-blank string, trimmed.
fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn items_of(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

fn parse<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::LifecycleStatus;
    use crate::query;
    use crate::repo::cards::VersionContent;
    use crate::repo::sources::{self, NewSource};
    use crate::repo::structure;

    const TEXT: &str = "Design favours blue links. Developers prefer black ones. The gateway routes requests.";

    fn card(
        tx: &Connection,
        zone: &str,
        card_type: CardType,
        title: &str,
        payload: &str,
    ) -> AppResult<(String, String)> {
        let content = VersionContent {
            title: title.into(),
            summary: format!("{title}, in short."),
            payload: CardPayload::default(),
            epistemic_status: EpistemicStatus::Disputed,
            lifecycle_status: LifecycleStatus::Active,
            effective_date: None,
        };
        let (card, version) = cards::insert_card(tx, card_type, &content, None)?;
        cards::add_membership(tx, &card, zone, true)?;
        tx.execute("UPDATE card_versions SET payload_json = ?2 WHERE id = ?1", params![version, payload])?;
        Ok((card, version))
    }

    fn excerpt(tx: &Connection, version: &str, source: &str, quote: &str, supports: Option<&str>) -> AppResult<()> {
        let start = TEXT.find(quote).unwrap() as i64;
        tx.execute(
            "INSERT INTO evidence (id, version_id, source_id, start_offset, end_offset, excerpt, supports)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![crate::util::new_id(), version, source, start, start + quote.len() as i64, quote, supports],
        )?;
        Ok(())
    }

    /// A version 1 map: a disputed question with two sourced alternatives,
    /// and a mechanism whose diagram is its subject's overview.
    fn legacy_map(db: &Db) -> (String, String, String) {
        db.write(|tx| {
            let subject = structure::insert_subject(tx, "Design System", None)?;
            let zone = structure::insert_zone(tx, &subject, "Guidelines", None)?;
            let source = sources::insert(
                tx,
                &NewSource {
                    title: None,
                    event_date: None,
                    raw_text: TEXT,
                    content_hash: "hash",
                    external_id: None,
                    source_url: None,
                },
            )?;
            let alternatives = r#"{"alternatives":[{"key":"blue","label":"Blue links"},
                {"key":"black","label":"Black links","detail":"Underlined"}]}"#;
            let (question, qv) = card(tx, &zone, CardType::Question, "Link color", alternatives)?;
            excerpt(tx, &qv, &source, "Design favours blue links.", Some("blue"))?;
            excerpt(tx, &qv, &source, "Developers prefer black ones.", Some("black"))?;
            let diagram = format!(
                r#"{{"diagram":{{"kind":"flow","nodes":[{{"id":"g","label":"Gateway"}},
                    {{"id":"q","label":"Link color","cardRef":"{question}","tone":"accent"}}],
                    "edges":[{{"from":"g","to":"q"}},{{"from":"g","to":"missing"}}]}}}}"#
            );
            let (mechanism, mv) = card(tx, &zone, CardType::Mechanism, "Routing", &diagram)?;
            excerpt(tx, &mv, &source, "The gateway routes requests.", None)?;
            tx.execute("UPDATE subjects SET overview_card_id = ?2 WHERE id = ?1", params![subject, mechanism])?;
            Ok((subject, question, mechanism))
        })
        .unwrap()
    }

    #[test]
    fn version_1_knowledge_becomes_claims_and_visuals_once() {
        let db = Db::in_memory().unwrap();
        let (subject, question, mechanism) = legacy_map(&db);
        assert_eq!(upgrade(&db).unwrap(), Upgraded { revisions: 2, visuals: 2 });

        let detail = db.read(|c| query::card::get(c, &question)).unwrap();
        let claims = &detail.card.payload.claims;
        assert_eq!(claims.len(), 2);
        assert_eq!(claims[1].text, "Black links: Underlined");
        assert_eq!(claims[0].epistemic_status, EpistemicStatus::Reported);
        let excerpt = |claim: &Claim| {
            let id = &claim.evidence_ids[0];
            detail.evidence.iter().find(|e| &e.id == id).unwrap().excerpt.clone()
        };
        assert_eq!((claims[0].evidence_ids.len(), excerpt(&claims[0])), (1, "Design favours blue links.".into()));
        assert_eq!(excerpt(&claims[1]), "Developers prefer black ones.");

        let routing = db.read(|c| query::card::get(c, &mechanism)).unwrap();
        assert_eq!(routing.card.payload.claims[0].text, "Routing, in short.");
        let visual = &routing.visuals[0];
        assert_eq!(visual.content.edges.len(), 1, "edges to unknown nodes are dropped");
        assert_eq!(visual.content.knowledge_refs, [mechanism.clone(), question.clone()]);
        let overview = db.read(|c| query::subject::get(c, &subject)).unwrap();
        assert_eq!(overview.visuals.len(), 1);
        let pointer: Option<String> =
            db.read(|c| Ok(c.query_row("SELECT overview_card_id FROM subjects", [], |row| row.get(0))?)).unwrap();
        assert_eq!(pointer, None);

        assert_eq!(upgrade(&db).unwrap(), Upgraded::default());
    }
}
