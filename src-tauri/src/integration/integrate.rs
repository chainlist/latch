//! Validates a proposal against the current state and applies it inside the
//! caller's transaction. Operations run in order; the first invalid one
//! fails the whole proposal, and since nothing commits until the end, a
//! rejected proposal leaves no trace in the graph (spec 6.4, test A11).
//!
//! The rules of spec 6.2 that the application can enforce live here:
//! reuse before create, no duplicate claims, explicit supersession and
//! dispute, stale revisions rejected, evidence for every material claim.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::proposal::{EvidenceInput, Operation, Proposal};
use super::quote;
use crate::domain::limits::*;
use crate::domain::payload::CardPayload;
use crate::domain::run::ChangeSummary;
use crate::domain::{check, CardType, EpistemicStatus, LifecycleStatus, RelationKind, UpdateDisposition};
use crate::error::{invalid, not_found, AppError, AppResult};
use crate::repo::cards::{self, VersionContent};
use crate::repo::evidence::{self, NewEvidence};
use crate::repo::{relations, search, structure};

/// One reversible effect of a run, recorded for undo (`changes_json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Change {
    Subject {
        id: String,
    },
    Zone {
        id: String,
    },
    /// A new card, with its first revision, evidence and primary membership.
    Card {
        id: String,
    },
    Version {
        card_id: String,
        version_id: String,
        previous_version_id: String,
    },
    Evidence {
        id: String,
    },
    Membership {
        card_id: String,
        zone_id: String,
    },
    Relation {
        id: String,
    },
    SubjectRelation {
        id: String,
    },
    Overview {
        subject_id: String,
        previous: Option<String>,
    },
}

pub struct Outcome {
    pub changes: Vec<Change>,
    pub summary: ChangeSummary,
}

/// The source being integrated: new evidence must quote it.
#[derive(Clone, Copy)]
pub struct SourceRef<'a> {
    pub id: &'a str,
    pub text: &'a str,
}

pub fn integrate(conn: &Connection, run_id: &str, source: SourceRef<'_>, proposal: &Proposal) -> AppResult<Outcome> {
    let mut integrator = Integrator::new(conn, run_id, source, proposal)?;
    for (index, operation) in proposal.operations.iter().enumerate() {
        integrator.apply(operation).map_err(|error| locate(index, operation, error))?;
    }
    integrator.finish()
}

fn locate(index: usize, operation: &Operation, error: AppError) -> AppError {
    let place = format!("Operation {} ({})", index + 1, operation.name());
    match error {
        AppError::Validation(message) => AppError::Validation(format!("{place}: {message}")),
        AppError::Conflict(message) => AppError::Conflict(format!("{place}: {message}")),
        other => other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Subject,
    Zone,
    Card,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Subject => "subject",
            Kind::Zone => "zone",
            Kind::Card => "card",
        })
    }
}

/// The temp id an operation declares, if it creates something.
fn declared(operation: &Operation) -> Option<(&str, Kind)> {
    match operation {
        Operation::CreateSubject { temp_id, .. } => Some((temp_id, Kind::Subject)),
        Operation::CreateZone { temp_id, .. } => Some((temp_id, Kind::Zone)),
        Operation::CreateCard { temp_id, .. } => Some((temp_id, Kind::Card)),
        _ => None,
    }
}

struct Integrator<'a> {
    conn: &'a Connection,
    run_id: &'a str,
    source: SourceRef<'a>,
    /// Every temp id of the proposal, with its durable id once created.
    temp: HashMap<String, (Kind, Option<String>)>,
    changes: Vec<Change>,
    summary: ChangeSummary,
    /// Cards whose current version changed: reindexed once at the end.
    touched: BTreeSet<String>,
    /// Revisions whose diagram card refs are resolved once all temp ids are bound.
    diagrams: Vec<(String, CardPayload)>,
}

impl<'a> Integrator<'a> {
    fn new(conn: &'a Connection, run_id: &'a str, source: SourceRef<'a>, proposal: &Proposal) -> AppResult<Self> {
        check::max_items("operations", &proposal.operations, OPERATIONS_MAX)?;
        let mut temp = HashMap::new();
        for (temp_id, kind) in proposal.operations.iter().filter_map(declared) {
            if temp_id.is_empty() || temp_id.len() > 64 || temp_id.chars().any(char::is_whitespace) {
                return Err(invalid(format!("Invalid tempId '{temp_id}'")));
            }
            if temp.insert(temp_id.to_string(), (kind, None)).is_some() {
                return Err(invalid(format!("Duplicate tempId '{temp_id}'")));
            }
        }
        Ok(Integrator {
            conn,
            run_id,
            source,
            temp,
            changes: Vec::new(),
            summary: ChangeSummary::default(),
            touched: BTreeSet::new(),
            diagrams: Vec::new(),
        })
    }

    fn apply(&mut self, operation: &Operation) -> AppResult<()> {
        match operation {
            Operation::CreateSubject { temp_id, title, description } => {
                self.create_subject(temp_id, title, description.as_deref())
            }
            Operation::CreateZone { temp_id, subject_ref, title, description } => {
                self.create_zone(temp_id, subject_ref, title, description.as_deref())
            }
            Operation::CreateCard {
                temp_id,
                zone_ref,
                card_type,
                title,
                summary,
                payload,
                epistemic_status,
                effective_date,
                evidence,
            } => {
                let zone_id = self.resolve(zone_ref, Kind::Zone)?;
                let content = self.content(*card_type, title, summary, payload, *epistemic_status, effective_date)?;
                let evidence = self.evidence(evidence, &content.payload)?;
                self.create_card(temp_id, &zone_id, *card_type, content, &evidence)
            }
            Operation::UpdateCard {
                card_ref,
                expected_revision,
                disposition,
                reason,
                title,
                summary,
                payload,
                epistemic_status,
                effective_date,
                evidence,
            } => self.update_card(
                card_ref,
                *expected_revision,
                *disposition,
                reason,
                (title, summary, payload, *epistemic_status, effective_date),
                evidence,
            ),
            Operation::AddEvidence { card_ref, evidence } => {
                let card_id = self.resolve(card_ref, Kind::Card)?;
                let current = self.current(&card_id)?;
                let evidence = self.evidence(evidence, &current.content.payload)?;
                self.attach(&current.version_id, &evidence)
            }
            Operation::AddMembership { card_ref, zone_ref } => {
                let card_id = self.resolve(card_ref, Kind::Card)?;
                let zone_id = self.resolve(zone_ref, Kind::Zone)?;
                if cards::add_membership(self.conn, &card_id, &zone_id, false)? {
                    self.changes.push(Change::Membership { card_id, zone_id });
                    self.summary.links_added += 1;
                }
                Ok(())
            }
            Operation::AddRelation { from_ref, to_ref, kind, inferred, rationale } => {
                let (from, to) = self.link_ends(from_ref, to_ref, Kind::Card, rationale.as_deref())?;
                if *kind == RelationKind::Supersedes && relations::supersession_cycle(self.conn, &from, &to)? {
                    return Err(invalid("This supersession would create a cycle"));
                }
                if let Some(id) = relations::insert(self.conn, &from, &to, *kind, *inferred, rationale.as_deref())? {
                    self.changes.push(Change::Relation { id });
                    self.summary.links_added += 1;
                }
                Ok(())
            }
            Operation::AddSubjectRelation { from_ref, to_ref, kind, inferred, rationale } => {
                let (from, to) = self.link_ends(from_ref, to_ref, Kind::Subject, rationale.as_deref())?;
                let inserted =
                    structure::insert_subject_relation(self.conn, &from, &to, *kind, *inferred, rationale.as_deref())?;
                if let Some(id) = inserted {
                    self.changes.push(Change::SubjectRelation { id });
                    self.summary.links_added += 1;
                }
                Ok(())
            }
            Operation::SetSubjectOverview { subject_ref, card_ref } => {
                let subject_id = self.resolve(subject_ref, Kind::Subject)?;
                let card_id = self.resolve(card_ref, Kind::Card)?;
                let current = self.current(&card_id)?;
                if current.card_type != CardType::Mechanism || current.content.payload.diagram.is_none() {
                    return Err(invalid("A subject overview must be a mechanism card with a diagram"));
                }
                let previous = structure::set_overview(self.conn, &subject_id, Some(&card_id))?;
                if previous.as_deref() != Some(card_id.as_str()) {
                    self.changes.push(Change::Overview { subject_id, previous });
                }
                Ok(())
            }
        }
    }

    // ---- references ------------------------------------------------------

    /// A temp id declared in this proposal (and already created) or a durable
    /// id that exists. Model-invented ids are rejected.
    fn resolve(&self, reference: &str, kind: Kind) -> AppResult<String> {
        if let Some((declared, id)) = self.temp.get(reference) {
            if *declared != kind {
                return Err(invalid(format!("'{reference}' refers to a {declared}, not a {kind}")));
            }
            return id
                .clone()
                .ok_or_else(|| invalid(format!("'{reference}' is used before the operation that creates it")));
        }
        let known = match kind {
            Kind::Subject => structure::subject_exists(self.conn, reference)?,
            Kind::Zone => structure::zone_subject(self.conn, reference)?.is_some(),
            Kind::Card => cards::card_exists(self.conn, reference)?,
        };
        if known {
            Ok(reference.to_string())
        } else {
            Err(invalid(format!("Unknown {kind} '{reference}'")))
        }
    }

    fn bind(&mut self, temp_id: &str, id: String) {
        if let Some(entry) = self.temp.get_mut(temp_id) {
            entry.1 = Some(id);
        }
    }

    fn link_ends(&self, from: &str, to: &str, kind: Kind, rationale: Option<&str>) -> AppResult<(String, String)> {
        let from = self.resolve(from, kind)?;
        let to = self.resolve(to, kind)?;
        if from == to {
            return Err(invalid(format!("A {kind} cannot be linked to itself")));
        }
        check::optional_text("rationale", rationale, REASON_MAX)?;
        Ok((from, to))
    }

    fn current(&self, card_id: &str) -> AppResult<cards::CurrentVersion> {
        cards::current(self.conn, card_id)?.ok_or_else(|| not_found(format!("current version of card {card_id}")))
    }

    // ---- structure -------------------------------------------------------

    fn create_subject(&mut self, temp_id: &str, title: &str, description: Option<&str>) -> AppResult<()> {
        check::text("title", title, TITLE_MAX)?;
        check::optional_text("description", description, DESCRIPTION_MAX)?;
        let id = match structure::find_subject_by_title(self.conn, title)? {
            Some(existing) => existing,
            None => {
                let id = structure::insert_subject(self.conn, title, description)?;
                search::index_subject(self.conn, &id)?;
                self.changes.push(Change::Subject { id: id.clone() });
                self.summary.subjects_created += 1;
                id
            }
        };
        self.bind(temp_id, id);
        Ok(())
    }

    fn create_zone(
        &mut self,
        temp_id: &str,
        subject_ref: &str,
        title: &str,
        description: Option<&str>,
    ) -> AppResult<()> {
        let subject_id = self.resolve(subject_ref, Kind::Subject)?;
        check::text("title", title, TITLE_MAX)?;
        check::optional_text("description", description, DESCRIPTION_MAX)?;
        let id = match structure::find_zone_by_title(self.conn, &subject_id, title)? {
            Some(existing) => existing,
            None => {
                let id = structure::insert_zone(self.conn, &subject_id, title, description)?;
                search::index_zone(self.conn, &id)?;
                self.changes.push(Change::Zone { id: id.clone() });
                self.summary.zones_created += 1;
                id
            }
        };
        self.bind(temp_id, id);
        Ok(())
    }

    // ---- cards -----------------------------------------------------------

    fn content(
        &self,
        card_type: CardType,
        title: &str,
        summary: &str,
        payload: &Option<CardPayload>,
        epistemic_status: EpistemicStatus,
        effective_date: &Option<String>,
    ) -> AppResult<VersionContent> {
        check::text("title", title, TITLE_MAX)?;
        check::text("summary", summary, SUMMARY_MAX)?;
        check::optional_date("effectiveDate", effective_date.as_deref())?;
        let payload = payload.clone().unwrap_or_default().normalized(card_type);
        payload.validate(card_type)?;
        for reference in payload.diagram.iter().flat_map(|d| d.nodes.iter()).filter_map(|n| n.card_ref.as_deref()) {
            let declared_card = matches!(self.temp.get(reference), Some((Kind::Card, _)));
            if !declared_card && !cards::card_exists(self.conn, reference)? {
                return Err(invalid(format!("Diagram node refers to unknown card '{reference}'")));
            }
        }
        Ok(VersionContent {
            title: title.to_string(),
            summary: summary.to_string(),
            payload,
            epistemic_status,
            lifecycle_status: LifecycleStatus::Active,
            effective_date: effective_date.clone(),
        })
    }

    /// Resolves quotes against the current source. Every material claim
    /// needs at least one.
    fn evidence(&self, inputs: &[EvidenceInput], payload: &CardPayload) -> AppResult<Vec<NewEvidence>> {
        if inputs.is_empty() {
            return Err(invalid("evidence must quote the source at least once"));
        }
        check::max_items("evidence", inputs, EVIDENCE_PER_OPERATION_MAX)?;
        inputs
            .iter()
            .map(|input| {
                check::optional_url("evidence.locatorUrl", input.locator_url.as_deref())?;
                check::optional_text("evidence.timestampLabel", input.timestamp_label.as_deref(), LABEL_MAX)?;
                if let Some(key) = &input.supports {
                    if !payload.has_alternative(key) {
                        return Err(invalid(format!("evidence supports unknown alternative '{key}'")));
                    }
                }
                let span = quote::resolve(self.source.text, &input.quote)?;
                Ok(NewEvidence {
                    source_id: self.source.id.to_string(),
                    start: span.start as i64,
                    end: span.end as i64,
                    excerpt: self.source.text[span.start..span.end].to_string(),
                    locator_url: input.locator_url.clone(),
                    timestamp_label: input.timestamp_label.clone(),
                    supports: input.supports.clone(),
                })
            })
            .collect()
    }

    fn create_card(
        &mut self,
        temp_id: &str,
        zone_id: &str,
        card_type: CardType,
        content: VersionContent,
        evidence: &[NewEvidence],
    ) -> AppResult<()> {
        // A restated claim supports the existing card instead of duplicating it.
        if let Some(existing) = cards::find_equivalent(self.conn, zone_id, card_type, &content.title, &content.summary)?
        {
            let current = self.current(&existing)?;
            self.attach(&current.version_id, evidence)?;
            self.bind(temp_id, existing);
            return Ok(());
        }
        let (card_id, version_id) = cards::insert_card(self.conn, card_type, &content, Some(self.run_id))?;
        cards::add_membership(self.conn, &card_id, zone_id, true)?;
        for item in evidence {
            evidence::insert(self.conn, &version_id, item)?;
        }
        self.changes.push(Change::Card { id: card_id.clone() });
        self.summary.cards_created += 1;
        self.defer_diagram(&version_id, content.payload);
        self.touched.insert(card_id.clone());
        self.bind(temp_id, card_id);
        Ok(())
    }

    fn update_card(
        &mut self,
        card_ref: &str,
        expected_revision: i64,
        disposition: UpdateDisposition,
        reason: &str,
        (title, summary, payload, status, effective_date): (
            &String,
            &String,
            &Option<CardPayload>,
            EpistemicStatus,
            &Option<String>,
        ),
        evidence: &[EvidenceInput],
    ) -> AppResult<()> {
        if self.temp.contains_key(card_ref) {
            return Err(invalid("update_card must target an existing card, not one created in this proposal"));
        }
        let card_id = self.resolve(card_ref, Kind::Card)?;
        let current = self.current(&card_id)?;
        if current.revision != expected_revision {
            return Err(AppError::Conflict(format!(
                "Card '{}' is at revision {}, the proposal expected {expected_revision}",
                current.content.title, current.revision
            )));
        }
        check::text("reason", reason, REASON_MAX)?;
        match disposition {
            UpdateDisposition::Supersede if !matches!(status, EpistemicStatus::Agreed | EpistemicStatus::Reported) => {
                return Err(invalid("A supersession needs an agreed or reported change; a proposal stays a proposal"));
            }
            UpdateDisposition::Dispute
                if !matches!(status, EpistemicStatus::Disputed | EpistemicStatus::Unresolved) =>
            {
                return Err(invalid("A dispute must be marked disputed or unresolved"));
            }
            _ => {}
        }
        let content = self.content(current.card_type, title, summary, payload, status, effective_date)?;
        let evidence = self.evidence(evidence, &content.payload)?;
        if content == current.content {
            // Same claim restated: more support, no new revision.
            return self.attach(&current.version_id, &evidence);
        }
        let version_id = cards::insert_version(
            self.conn,
            &card_id,
            current.revision + 1,
            &content,
            Some(reason),
            Some(self.run_id),
        )?;
        evidence::carry_forward(self.conn, &current.version_id, &version_id)?;
        for item in &evidence {
            evidence::insert(self.conn, &version_id, item)?;
        }
        cards::set_current(self.conn, &card_id, Some(&version_id))?;
        self.changes.push(Change::Version {
            card_id: card_id.clone(),
            version_id: version_id.clone(),
            previous_version_id: current.version_id,
        });
        self.summary.cards_updated += 1;
        self.defer_diagram(&version_id, content.payload);
        self.touched.insert(card_id);
        Ok(())
    }

    /// Adds excerpts to an existing revision, skipping spans it already has.
    fn attach(&mut self, version_id: &str, evidence: &[NewEvidence]) -> AppResult<()> {
        for item in evidence {
            if let Some(id) = evidence::insert(self.conn, version_id, item)? {
                self.changes.push(Change::Evidence { id });
                self.summary.evidence_added += 1;
            }
        }
        Ok(())
    }

    fn defer_diagram(&mut self, version_id: &str, payload: CardPayload) {
        let has_refs = payload.diagram.iter().flat_map(|d| d.nodes.iter()).any(|n| n.card_ref.is_some());
        if has_refs {
            self.diagrams.push((version_id.to_string(), payload));
        }
    }

    fn finish(mut self) -> AppResult<Outcome> {
        for (version_id, mut payload) in std::mem::take(&mut self.diagrams) {
            if let Some(diagram) = payload.diagram.as_mut() {
                diagram.map_card_refs(|reference| self.resolve(reference, Kind::Card))?;
            }
            cards::set_payload(self.conn, &version_id, &payload)?;
        }
        for card_id in &self.touched {
            search::index_card(self.conn, card_id)?;
        }
        for change in &self.changes {
            let subject = match change {
                Change::Subject { id } | Change::Overview { subject_id: id, .. } => Some(id.clone()),
                Change::Zone { id } | Change::Membership { zone_id: id, .. } => structure::zone_subject(self.conn, id)?,
                Change::Card { id } | Change::Version { card_id: id, .. } => structure::card_subject(self.conn, id)?,
                Change::Evidence { id } => structure::evidence_subject(self.conn, id)?,
                Change::Relation { .. } | Change::SubjectRelation { .. } => None,
            };
            if let Some(id) = subject {
                self.summary.touch_subject(&id);
            }
        }
        Ok(Outcome { changes: self.changes, summary: self.summary })
    }
}
