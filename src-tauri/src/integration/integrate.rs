//! Validates a run's answers against the current state and applies them
//! inside the caller's transaction. The first invalid part of the
//! integration fails the whole run, and since nothing commits until the end,
//! a rejected run leaves no trace in the graph (spec 6.4, test A11).
//!
//! Order: the extraction's excerpts are already resolved against the source
//! (`extraction`); the integration's operations run as written; its coverage
//! and warnings are checked once every temporary id is bound; the visuals
//! run last, so a visual can draw cards created anywhere in the run. A
//! visual that fails validation is rolled back on its own (a savepoint): the
//! cards stay, and the run reports the visuals step as failed.
//!
//! The rules the application can enforce live here: reuse before create, no
//! duplicate claims, evidence for every claim, a proposal never replaces an
//! agreed card, stale revisions are rejected, one revision per card per run.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::extraction::{locate, Extracted};
use super::proposal::{
    CardContent, CardPatch, CoverageInput, IntegrationAnswer, Operation, ProposedVisual, VisualOperation,
    VisualsAnswer, WarningInput,
};
use crate::db;
use crate::domain::limits::*;
use crate::domain::payload::Claim;
use crate::domain::run::{ChangeSummary, CoverageEntry, RunWarning};
use crate::domain::{
    check, CardType, CoverageDisposition, EpistemicStatus, LifecycleStatus, RelationKind, VisualScope,
};
use crate::error::{invalid, not_found, AppError, AppResult};
use crate::repo::cards::{self, CurrentVersion, VersionContent};
use crate::repo::evidence::{self, NewEvidence};
use crate::repo::relations::{self, NewLink};
use crate::repo::{search, structure, visuals};
use crate::util::normalize_key;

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
    /// A new revision of an existing card.
    Version {
        card_id: String,
        version_id: String,
        previous_version_id: String,
        /// The card's type before the run, when the run changed it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        previous_type: Option<CardType>,
    },
    Membership {
        card_id: String,
        zone_id: String,
    },
    /// A card's primary zone changed from `from_zone_id` (where it sat in
    /// `from_slot`) to `to_zone_id`.
    Move {
        card_id: String,
        from_zone_id: String,
        from_slot: i64,
        to_zone_id: String,
        /// The card was already a secondary member of `to_zone_id`.
        was_member: bool,
    },
    Relation {
        id: String,
    },
    SubjectRelation {
        id: String,
    },
    /// A new visual with its first revision.
    Visual {
        id: String,
    },
    VisualVersion {
        visual_id: String,
        version_id: String,
        previous_version_id: String,
    },
}

pub struct Outcome {
    pub changes: Vec<Change>,
    pub summary: ChangeSummary,
    /// The model's account of the source, with durable target ids.
    pub coverage: Vec<CoverageEntry>,
    pub warnings: Vec<RunWarning>,
    /// Zones whose cards changed (added, moved in or out, reworded), in the
    /// order first touched: the visuals step draws for these. A card that
    /// only gained evidence changes no zone.
    pub changed_zones: Vec<String>,
    /// Subjects, zones and cards this run created, by durable id, with the
    /// temporary id the integration gave them: the visuals step names them
    /// by it, since a rehearsal's durable ids are not kept.
    pub created: HashMap<String, String>,
    /// Why the visuals were rolled back, when they were invalid.
    pub visuals_error: Option<AppError>,
}

/// The source being integrated: new evidence must quote it.
#[derive(Clone, Copy)]
pub struct SourceRef<'a> {
    pub id: &'a str,
    pub text: &'a str,
}

/// What one run applies: the checked extraction, the integration, and the
/// visuals when that step ran.
#[derive(Clone, Copy)]
pub struct Plan<'a> {
    pub extracted: &'a Extracted,
    pub integration: &'a IntegrationAnswer,
    pub visuals: Option<&'a VisualsAnswer>,
}

pub fn integrate(conn: &Connection, run_id: &str, source: SourceRef<'_>, plan: Plan<'_>) -> AppResult<Outcome> {
    let integration = plan.integration;
    if integration.source_id != source.id {
        return Err(invalid(format!(
            "The integration is for source '{}', not the one being integrated",
            integration.source_id
        )));
    }
    check::max_items("operations", &integration.operations, OPERATIONS_MAX)?;
    check::max_items("coverage", &integration.coverage, COVERAGE_MAX)?;
    check::max_items("warnings", &integration.warnings, WARNINGS_MAX)?;
    let mut integrator = Integrator::new(conn, run_id, source, plan.extracted, integration)?;

    for (index, operation) in integration.operations.iter().enumerate() {
        let place = || format!("Operation {} ({})", index + 1, operation.name());
        integrator.apply(operation).map_err(|error| locate(place(), error))?;
    }

    let mut accounted = HashSet::new();
    let mut coverage = Vec::with_capacity(integration.coverage.len());
    for entry in &integration.coverage {
        let place = || format!("Coverage '{}'", entry.knowledge_id);
        if !accounted.insert(entry.knowledge_id.as_str()) {
            return Err(locate(place(), invalid("the knowledge_id is used twice")));
        }
        coverage.push(integrator.coverage(entry).map_err(|error| locate(place(), error))?);
    }
    let mut warnings = integrator.warnings(&integration.warnings)?;

    let mut created = HashMap::new();
    let new_ids: HashSet<&str> = integrator
        .changes
        .iter()
        .filter_map(|change| match change {
            Change::Subject { id } | Change::Zone { id } | Change::Card { id } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    for (temp_id, _) in integration.operations.iter().filter_map(declared) {
        if let Some((_, Some(id))) = integrator.temp.get(temp_id) {
            if new_ids.contains(id.as_str()) {
                created.entry(id.clone()).or_insert_with(|| temp_id.to_string());
            }
        }
    }

    let visuals_error = match plan.visuals {
        Some(answer) => {
            let mark = integrator.changes.len();
            match db::attempt(conn, || integrator.visuals(answer))? {
                Ok(mut drawn) => {
                    warnings.append(&mut drawn);
                    None
                }
                Err(error) => {
                    integrator.changes.truncate(mark);
                    Some(error)
                }
            }
        }
        None => None,
    };
    let mut outcome = integrator.finish(coverage, warnings)?;
    outcome.created = created;
    outcome.visuals_error = visuals_error;
    Ok(outcome)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Subject,
    Zone,
    Card,
    Visual,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Subject => "subject",
            Kind::Zone => "zone",
            Kind::Card => "card",
            Kind::Visual => "visual",
        })
    }
}

impl From<VisualScope> for Kind {
    fn from(scope: VisualScope) -> Self {
        match scope {
            VisualScope::Subject => Kind::Subject,
            VisualScope::Zone => Kind::Zone,
            VisualScope::Card => Kind::Card,
        }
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

/// The content a patch gives an existing card: its current content with the
/// patch's fields and claim changes. Claims keep the evidence row ids they
/// cite, which resolve like any existing excerpt; new support is added to
/// it. A claim added in words the card already holds joins that claim (or,
/// when that claim is being removed, keeps its evidence).
fn patched(current: &CurrentVersion, patch: &CardPatch) -> AppResult<CardContent> {
    let held = &current.content.payload.claims;
    let index = |value: i64| {
        usize::try_from(value).ok().filter(|i| *i < held.len()).ok_or_else(|| {
            invalid(format!(
                "\"{}\" has {} claims: claim_index {value} is not one of them",
                current.content.title,
                held.len()
            ))
        })
    };
    let mut claims: Vec<Option<Claim>> = held.iter().cloned().map(Some).collect();
    let removed = patch.remove_claims.iter().map(|i| index(*i)).collect::<AppResult<HashSet<_>>>()?;
    for change in &patch.change_claims {
        let at = index(change.claim_index)?;
        if removed.contains(&at) {
            return Err(invalid(format!("claim_index {at} is both changed and removed")));
        }
        let Some(claim) = claims[at].as_mut() else { continue };
        if let Some(text) = &change.text {
            claim.text = text.clone();
        }
        if let Some(status) = change.epistemic_status {
            claim.epistemic_status = status;
        }
        extend_unique(&mut claim.evidence_ids, &change.add_evidence_ids);
    }
    for at in &removed {
        claims[*at] = None;
    }
    let mut claims: Vec<Claim> = claims.into_iter().flatten().collect();
    for added in &patch.add_claims {
        let key = normalize_key(&added.text);
        if let Some(kept) = claims.iter_mut().find(|claim| normalize_key(&claim.text) == key) {
            extend_unique(&mut kept.evidence_ids, &added.evidence_ids);
            continue;
        }
        let mut claim = added.clone();
        if let Some(before) = held.iter().find(|claim| normalize_key(&claim.text) == key) {
            claim.evidence_ids = before.evidence_ids.clone();
            extend_unique(&mut claim.evidence_ids, &added.evidence_ids);
        }
        claims.push(claim);
    }
    let content = &current.content;
    Ok(CardContent {
        card_type: patch.card_type.unwrap_or(current.card_type),
        title: patch.title.clone().unwrap_or_else(|| content.title.clone()),
        summary: patch.summary.clone().unwrap_or_else(|| content.summary.clone()),
        rationale: patch.rationale.clone().or_else(|| content.payload.rationale.clone()),
        epistemic_status: patch.epistemic_status.unwrap_or(content.epistemic_status),
        lifecycle_status: LifecycleStatus::Active,
        effective_date: patch.effective_date.clone().or_else(|| content.effective_date.clone()),
        claims,
        action: patch.action.clone().or_else(|| content.payload.action.clone()),
    })
}

fn extend_unique(ids: &mut Vec<String>, more: &[String]) {
    for id in more {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
}

/// A card revision being written: its content, with each claim's support as
/// excerpts (evidence rows only get their ids once the revision exists).
#[derive(Clone)]
struct Draft {
    card_type: CardType,
    content: VersionContent,
    /// One list per claim, in claim order, without repeated spans.
    support: Vec<Vec<NewEvidence>>,
}

impl Draft {
    /// Whether storing `self` would repeat `other`.
    fn same_as(&self, other: &Draft) -> bool {
        self.card_type == other.card_type && self.bare() == other.bare() && self.spans() == other.spans()
    }

    /// The content without evidence row ids, which differ between revisions.
    fn bare(&self) -> VersionContent {
        let mut content = self.content.clone();
        for claim in &mut content.payload.claims {
            claim.evidence_ids.clear();
        }
        content
    }

    fn spans(&self) -> Vec<Vec<(&str, i64, i64)>> {
        self.support
            .iter()
            .map(|excerpts| {
                let mut spans: Vec<_> = excerpts.iter().map(span).collect();
                spans.sort_unstable();
                spans
            })
            .collect()
    }

    /// How many distinct spans this draft cites that `before` does not.
    fn new_spans(&self, before: Option<&Draft>) -> u32 {
        let known: HashSet<_> = before.into_iter().flat_map(|d| d.support.iter().flatten()).map(span).collect();
        let fresh: HashSet<_> = self.support.iter().flatten().map(span).filter(|s| !known.contains(s)).collect();
        fresh.len() as u32
    }

    /// The claim stated in the same words, if any.
    fn claim_like(&self, text: &str) -> Option<usize> {
        let wanted = normalize_key(text);
        self.content.payload.claims.iter().position(|claim| normalize_key(&claim.text) == wanted)
    }
}

fn span(excerpt: &NewEvidence) -> (&str, i64, i64) {
    (excerpt.source_id.as_str(), excerpt.start, excerpt.end)
}

/// Adds an excerpt unless the same span is already there.
fn add_unique(list: &mut Vec<NewEvidence>, excerpt: NewEvidence) {
    if !list.iter().any(|known| known.same_span(&excerpt)) {
        list.push(excerpt);
    }
}

/// Blank text means absent.
fn present(text: &str) -> Option<&str> {
    Some(text).filter(|t| !t.trim().is_empty())
}

struct Integrator<'a> {
    conn: &'a Connection,
    run_id: &'a str,
    source: SourceRef<'a>,
    /// The checked extraction: its excerpts are the run's new evidence, and
    /// coverage and warnings may name its units.
    extracted: &'a Extracted,
    /// Temp ids of subjects, zones, cards and visuals, with the durable id
    /// once the operation that declares them has run.
    temp: HashMap<String, (Kind, Option<String>)>,
    changes: Vec<Change>,
    evidence_added: u32,
    /// Cards whose current revision changed: reindexed once at the end.
    touched: BTreeSet<String>,
    /// See [`Outcome::changed_zones`].
    changed_zones: Vec<String>,
}

impl<'a> Integrator<'a> {
    fn new(
        conn: &'a Connection,
        run_id: &'a str,
        source: SourceRef<'a>,
        extracted: &'a Extracted,
        integration: &IntegrationAnswer,
    ) -> AppResult<Self> {
        let mut integrator = Integrator {
            conn,
            run_id,
            source,
            extracted,
            temp: HashMap::new(),
            changes: Vec::new(),
            evidence_added: 0,
            touched: BTreeSet::new(),
            changed_zones: Vec::new(),
        };
        for (temp_id, kind) in integration.operations.iter().filter_map(declared) {
            integrator.declare(temp_id, kind)?;
        }
        Ok(integrator)
    }

    /// A temporary id must be well formed, declared once, and name nothing
    /// the extraction already named.
    fn declare(&mut self, temp_id: &str, kind: Kind) -> AppResult<()> {
        check::id("Temporary id", temp_id)?;
        if self.temp.contains_key(temp_id)
            || self.extracted.excerpts.contains_key(temp_id)
            || self.extracted.is_unit(temp_id)
        {
            return Err(invalid(format!("The temporary id '{temp_id}' is declared twice")));
        }
        self.temp.insert(temp_id.to_string(), (kind, None));
        Ok(())
    }

    fn apply(&mut self, operation: &Operation) -> AppResult<()> {
        match operation {
            Operation::CreateSubject { temp_id, title, description } => {
                self.create_subject(temp_id, title, description)
            }
            Operation::CreateZone { temp_id, subject_id, title, description } => {
                self.create_zone(temp_id, subject_id, title, description)
            }
            Operation::CreateCard { temp_id, primary_zone_id, content } => {
                self.create_card(temp_id, primary_zone_id, content)
            }
            Operation::UpdateCard(patch) => self.update_card(patch),
            Operation::AddEvidence { card_id, claim_index, expected_revision, evidence_ids } => {
                self.add_evidence(card_id, *claim_index, *expected_revision, evidence_ids)
            }
            Operation::AddMembership { card_id, zone_id, reason } => {
                let card_id = self.resolve(card_id, Kind::Card)?;
                let zone_id = self.resolve(zone_id, Kind::Zone)?;
                check::text("reason", reason, REASON_MAX)?;
                if cards::add_membership(self.conn, &card_id, &zone_id, false)? {
                    self.zone_changed(&zone_id);
                    self.changes.push(Change::Membership { card_id, zone_id });
                }
                Ok(())
            }
            Operation::MoveCard { card_id, zone_id, reason } => {
                let card_id = self.resolve(card_id, Kind::Card)?;
                let zone_id = self.resolve(zone_id, Kind::Zone)?;
                check::text("reason", reason, REASON_MAX)?;
                if let Some(previous) = cards::move_card(self.conn, &card_id, &zone_id)? {
                    self.zone_changed(&previous.zone_id);
                    self.zone_changed(&zone_id);
                    self.changes.push(Change::Move {
                        card_id,
                        from_zone_id: previous.zone_id,
                        from_slot: previous.layout_slot,
                        to_zone_id: zone_id,
                        was_member: previous.was_member,
                    });
                }
                Ok(())
            }
            Operation::AddRelation { from_card_id, to_card_id, kind, inferred, rationale, evidence_ids } => {
                let from = self.resolve(from_card_id, Kind::Card)?;
                let to = self.resolve(to_card_id, Kind::Card)?;
                let evidence = self.link_evidence((&from, &to, Kind::Card), *inferred, rationale, evidence_ids)?;
                if *kind == RelationKind::Supersedes && relations::supersession_cycle(self.conn, &from, &to)? {
                    return Err(invalid("This supersession would create a cycle"));
                }
                let link =
                    NewLink { from: &from, to: &to, kind: *kind, inferred: *inferred, rationale, evidence: &evidence };
                if let Some(id) = relations::insert(self.conn, &link)? {
                    self.changes.push(Change::Relation { id });
                }
                Ok(())
            }
            Operation::AddSubjectRelation {
                from_subject_id,
                to_subject_id,
                kind,
                inferred,
                rationale,
                evidence_ids,
            } => {
                let from = self.resolve(from_subject_id, Kind::Subject)?;
                let to = self.resolve(to_subject_id, Kind::Subject)?;
                let evidence = self.link_evidence((&from, &to, Kind::Subject), *inferred, rationale, evidence_ids)?;
                let link =
                    NewLink { from: &from, to: &to, kind: *kind, inferred: *inferred, rationale, evidence: &evidence };
                if let Some(id) = relations::insert_subject_relation(self.conn, &link)? {
                    self.changes.push(Change::SubjectRelation { id });
                }
                Ok(())
            }
        }
    }

    fn zone_changed(&mut self, zone_id: &str) {
        if !self.changed_zones.iter().any(|known| known == zone_id) {
            self.changed_zones.push(zone_id.to_string());
        }
    }

    // ---- references ------------------------------------------------------

    /// A temp id declared in this proposal (and already created) or a durable
    /// id that exists. Model-invented ids are rejected.
    fn resolve(&self, reference: &str, kind: Kind) -> AppResult<String> {
        if let Some((declared, id)) = self.temp.get(reference) {
            if *declared != kind {
                return Err(invalid(format!("'{reference}' is a {declared}, not a {kind}")));
            }
            return id
                .clone()
                .ok_or_else(|| invalid(format!("'{reference}' is used before the operation that creates it")));
        }
        if self.extracted.excerpts.contains_key(reference) {
            return Err(invalid(format!("'{reference}' is evidence, not a {kind}")));
        }
        if self.exists(reference, kind)? {
            Ok(reference.to_string())
        } else {
            Err(invalid(format!("Unknown {kind} '{reference}'")))
        }
    }

    fn exists(&self, id: &str, kind: Kind) -> AppResult<bool> {
        match kind {
            Kind::Subject => structure::subject_exists(self.conn, id),
            Kind::Zone => Ok(structure::zone_subject(self.conn, id)?.is_some()),
            Kind::Card => cards::card_exists(self.conn, id),
            Kind::Visual => visuals::visual_exists(self.conn, id),
        }
    }

    /// The durable id of a subject, zone, card or visual, whichever it names.
    fn any(&self, reference: &str) -> AppResult<String> {
        if let Some((kind, _)) = self.temp.get(reference) {
            return self.resolve(reference, *kind);
        }
        for kind in [Kind::Card, Kind::Zone, Kind::Subject, Kind::Visual] {
            if self.exists(reference, kind)? {
                return Ok(reference.to_string());
            }
        }
        Err(invalid(format!("Unknown id '{reference}': expected a subject, zone, card or visual")))
    }

    /// The excerpt an evidence id names: one the extraction found in this
    /// source, or an existing excerpt from the input.
    fn excerpt(&self, reference: &str) -> AppResult<NewEvidence> {
        if let Some(found) = self.extracted.excerpts.get(reference) {
            return Ok(found.clone());
        }
        if let Some((kind, _)) = self.temp.get(reference) {
            return Err(invalid(format!("'{reference}' is a {kind}, not evidence")));
        }
        evidence::get(self.conn, reference)?.ok_or_else(|| invalid(format!("Unknown evidence '{reference}'")))
    }

    fn bind(&mut self, temp_id: &str, id: String) {
        if let Some(entry) = self.temp.get_mut(temp_id) {
            entry.1 = Some(id);
        }
    }

    /// The revision the model saw. One this run wrote is not it: the model
    /// saw the one before.
    fn seen_revision(&self, revision: i64, written_by: Option<&str>) -> i64 {
        if written_by == Some(self.run_id) {
            revision - 1
        } else {
            revision
        }
    }

    /// Checks a link's ends and rationale; returns the excerpts that state it.
    fn link_evidence(
        &self,
        (from, to, kind): (&str, &str, Kind),
        inferred: bool,
        rationale: &str,
        evidence_ids: &[String],
    ) -> AppResult<Vec<NewEvidence>> {
        if from == to {
            return Err(invalid(format!("A {kind} cannot be linked to itself")));
        }
        check::text("rationale", rationale, REASON_MAX)?;
        check::max_items("evidence_ids", evidence_ids, EVIDENCE_PER_CLAIM_MAX)?;
        let mut evidence = Vec::new();
        for id in evidence_ids {
            add_unique(&mut evidence, self.excerpt(id)?);
        }
        if !inferred && evidence.is_empty() {
            return Err(invalid("A relation the source states needs evidence; one without evidence is inferred"));
        }
        Ok(evidence)
    }

    // ---- structure -------------------------------------------------------

    fn create_subject(&mut self, temp_id: &str, title: &str, description: &str) -> AppResult<()> {
        check::text("title", title, TITLE_MAX)?;
        let description = present(description);
        check::optional_text("description", description, DESCRIPTION_MAX)?;
        let id = match structure::find_subject_by_title(self.conn, title)? {
            Some(existing) => existing,
            None => {
                let id = structure::insert_subject(self.conn, title, description)?;
                search::index_subject(self.conn, &id)?;
                self.changes.push(Change::Subject { id: id.clone() });
                id
            }
        };
        self.bind(temp_id, id);
        Ok(())
    }

    fn create_zone(&mut self, temp_id: &str, subject_ref: &str, title: &str, description: &str) -> AppResult<()> {
        let subject_id = self.resolve(subject_ref, Kind::Subject)?;
        check::text("title", title, TITLE_MAX)?;
        let description = present(description);
        check::optional_text("description", description, DESCRIPTION_MAX)?;
        let id = match structure::find_zone_by_title(self.conn, &subject_id, title)? {
            Some(existing) => existing,
            None => {
                let id = structure::insert_zone(self.conn, &subject_id, title, description)?;
                search::index_zone(self.conn, &id)?;
                self.changes.push(Change::Zone { id: id.clone() });
                id
            }
        };
        self.bind(temp_id, id);
        Ok(())
    }

    // ---- cards -----------------------------------------------------------

    fn current(&self, card_id: &str) -> AppResult<CurrentVersion> {
        cards::current(self.conn, card_id)?.ok_or_else(|| not_found(format!("current version of card {card_id}")))
    }

    /// Validates proposed card content and resolves its claims' evidence.
    fn draft(&self, content: &CardContent) -> AppResult<Draft> {
        check::text("title", &content.title, TITLE_MAX)?;
        check::text("summary", &content.summary, SUMMARY_MAX)?;
        check::optional_date("effective_date", content.effective_date.as_deref())?;
        if content.lifecycle_status != LifecycleStatus::Active {
            return Err(invalid("lifecycle_status must be active: replaced revisions stay in the card's history"));
        }
        let payload = content.payload();
        payload.validate()?;
        if content.epistemic_status == EpistemicStatus::Disputed && payload.claims.len() < 2 {
            return Err(invalid("A disputed card keeps each incompatible claim: it needs at least two claims"));
        }
        let mut support = Vec::with_capacity(payload.claims.len());
        for claim in &payload.claims {
            let mut excerpts = Vec::new();
            for id in &claim.evidence_ids {
                add_unique(&mut excerpts, self.excerpt(id)?);
            }
            support.push(excerpts);
        }
        Ok(Draft {
            card_type: content.card_type,
            content: VersionContent {
                title: content.title.clone(),
                summary: content.summary.clone(),
                payload,
                epistemic_status: content.epistemic_status,
                lifecycle_status: LifecycleStatus::Active,
                effective_date: content.effective_date.clone(),
            },
            support,
        })
    }

    /// A card's current revision as a draft.
    fn draft_of(&self, current: &CurrentVersion) -> AppResult<Draft> {
        let rows: HashMap<String, NewEvidence> =
            evidence::of_version(self.conn, &current.version_id)?.into_iter().collect();
        let support = current
            .content
            .payload
            .claims
            .iter()
            .map(|claim| claim.evidence_ids.iter().filter_map(|id| rows.get(id).cloned()).collect())
            .collect();
        Ok(Draft { card_type: current.card_type, content: current.content.clone(), support })
    }

    /// Stores a draft as the content of `version_id`, with its evidence rows.
    fn write(&self, version_id: &str, draft: &Draft) -> AppResult<()> {
        evidence::delete_for_version(self.conn, version_id)?;
        let mut content = draft.content.clone();
        for (claim, excerpts) in content.payload.claims.iter_mut().zip(&draft.support) {
            claim.evidence_ids = excerpts
                .iter()
                .map(|excerpt| evidence::insert(self.conn, version_id, excerpt))
                .collect::<AppResult<_>>()?;
        }
        cards::rewrite_version(self.conn, version_id, &content)
    }

    fn create_card(&mut self, temp_id: &str, zone_ref: &str, content: &CardContent) -> AppResult<()> {
        let zone_id = self.resolve(zone_ref, Kind::Zone)?;
        let draft = self.draft(content)?;
        let (title, summary) = (&draft.content.title, &draft.content.summary);
        let card_id = match cards::find_equivalent(self.conn, &zone_id, draft.card_type, title, summary)? {
            // A restatement supports the existing card instead of duplicating it.
            Some(existing) => {
                let current = self.current(&existing)?;
                let mut merged = self.draft_of(&current)?;
                for (claim, excerpts) in draft.content.payload.claims.into_iter().zip(draft.support) {
                    match merged.claim_like(&claim.text) {
                        Some(index) => excerpts.into_iter().for_each(|e| add_unique(&mut merged.support[index], e)),
                        None => {
                            merged.content.payload.claims.push(claim);
                            merged.support.push(excerpts);
                        }
                    }
                }
                check::max_items("claims", &merged.content.payload.claims, CLAIMS_MAX)?;
                self.revise(&existing, current, merged, "Restated by another source")?;
                existing
            }
            None => {
                let (card_id, version_id) =
                    cards::insert_card(self.conn, draft.card_type, &draft.content, Some(self.run_id))?;
                self.write(&version_id, &draft)?;
                cards::add_membership(self.conn, &card_id, &zone_id, true)?;
                self.zone_changed(&zone_id);
                self.evidence_added += draft.new_spans(None);
                self.changes.push(Change::Card { id: card_id.clone() });
                self.touched.insert(card_id.clone());
                card_id
            }
        };
        self.bind(temp_id, card_id);
        Ok(())
    }

    fn update_card(&mut self, patch: &CardPatch) -> AppResult<()> {
        if self.temp.contains_key(&patch.card_id) {
            return Err(invalid("update_card revises an existing card; a new card is written whole by create_card"));
        }
        let card_id = self.resolve(&patch.card_id, Kind::Card)?;
        let current = self.current(&card_id)?;
        let seen = self.seen_revision(current.revision, current.run_id.as_deref());
        if seen != patch.expected_revision {
            return Err(AppError::Conflict(format!(
                "\"{}\" is at revision {seen}, the proposal expected {}",
                current.content.title, patch.expected_revision
            )));
        }
        check::text("reason", &patch.reason, REASON_MAX)?;
        let draft = self.draft(&patched(&current, patch)?)?;
        if current.content.epistemic_status == EpistemicStatus::Agreed
            && draft.content.epistemic_status == EpistemicStatus::Proposed
        {
            return Err(invalid(format!(
                "\"{}\" is agreed and a proposal does not replace it: keep it, or record the proposal as its own card",
                current.content.title
            )));
        }
        self.revise(&card_id, current, draft, &patch.reason)
    }

    fn add_evidence(
        &mut self,
        card_ref: &str,
        claim_index: i64,
        expected_revision: Option<i64>,
        evidence_ids: &[String],
    ) -> AppResult<()> {
        let created_here = self.temp.contains_key(card_ref);
        let card_id = self.resolve(card_ref, Kind::Card)?;
        let current = self.current(&card_id)?;
        if let (Some(expected), false) = (expected_revision, created_here) {
            let seen = self.seen_revision(current.revision, current.run_id.as_deref());
            if seen != expected {
                return Err(AppError::Conflict(format!(
                    "\"{}\" is at revision {seen}, the proposal expected {expected}",
                    current.content.title
                )));
            }
        }
        check::some_items("evidence_ids", evidence_ids, EVIDENCE_PER_CLAIM_MAX)?;
        let mut draft = self.draft_of(&current)?;
        let claims = draft.support.len();
        let index = usize::try_from(claim_index).ok().filter(|i| *i < claims).ok_or_else(|| {
            invalid(format!(
                "\"{}\" has {claims} claims: claim_index {claim_index} is not one of them",
                current.content.title
            ))
        })?;
        for id in evidence_ids {
            add_unique(&mut draft.support[index], self.excerpt(id)?);
        }
        self.revise(&card_id, current, draft, "More evidence")
    }

    /// Makes `draft` the card's current content: a new revision, or the one
    /// this run already wrote, refined in place. Nothing happens when it
    /// would repeat the current revision.
    fn revise(&mut self, card_id: &str, current: CurrentVersion, draft: Draft, reason: &str) -> AppResult<()> {
        let before = self.draft_of(&current)?;
        if draft.same_as(&before) {
            return Ok(());
        }
        // More evidence alone changes nothing a visual draws.
        if draft.card_type != before.card_type || draft.bare() != before.bare() {
            for zone_id in cards::zones_of(self.conn, card_id)? {
                self.zone_changed(&zone_id);
            }
        }
        self.evidence_added += draft.new_spans(Some(&before));
        let retyped = draft.card_type != current.card_type;
        if retyped {
            cards::set_type(self.conn, card_id, draft.card_type)?;
        }
        if current.run_id.as_deref() == Some(self.run_id) {
            if retyped {
                self.note_previous_type(card_id, current.card_type);
            }
            self.write(&current.version_id, &draft)?;
        } else {
            let version_id = cards::insert_version(
                self.conn,
                card_id,
                current.revision + 1,
                &draft.content,
                Some(reason),
                Some(self.run_id),
            )?;
            self.write(&version_id, &draft)?;
            cards::set_current(self.conn, card_id, Some(&version_id))?;
            self.changes.push(Change::Version {
                card_id: card_id.to_string(),
                version_id,
                previous_version_id: current.version_id,
                previous_type: retyped.then_some(current.card_type),
            });
        }
        self.touched.insert(card_id.to_string());
        Ok(())
    }

    /// A card this run already revised changes type later in the run: undo
    /// must still restore the type it had before the run.
    fn note_previous_type(&mut self, card_id: &str, before: CardType) {
        for change in &mut self.changes {
            if let Change::Version { card_id: id, previous_type, .. } = change {
                if id == card_id && previous_type.is_none() {
                    *previous_type = Some(before);
                }
            }
        }
    }

    // ---- visuals ---------------------------------------------------------

    /// Applies the visuals step's answer; returns its warnings. Runs inside
    /// a savepoint: on error the caller rolls back what it wrote.
    fn visuals(&mut self, answer: &VisualsAnswer) -> AppResult<Vec<RunWarning>> {
        if answer.source_id != self.source.id {
            return Err(invalid(format!(
                "The visuals are for source '{}', not the one being integrated",
                answer.source_id
            )));
        }
        check::max_items("visuals", &answer.visuals, OPERATIONS_MAX)?;
        check::max_items("warnings", &answer.warnings, WARNINGS_MAX)?;
        let declared: Vec<&str> = answer.visuals.iter().filter_map(|v| v.temp_id.as_deref()).collect();
        let result = self.draw(answer);
        if result.is_err() {
            // Nothing the failed visuals declared stays resolvable.
            for temp_id in declared {
                if matches!(self.temp.get(temp_id), Some((Kind::Visual, _))) {
                    self.temp.remove(temp_id);
                }
            }
        }
        result
    }

    fn draw(&mut self, answer: &VisualsAnswer) -> AppResult<Vec<RunWarning>> {
        for (index, visual) in answer.visuals.iter().enumerate() {
            if let Some(temp_id) = &visual.temp_id {
                self.declare(temp_id, Kind::Visual).map_err(|e| locate(format!("Visual {}", index + 1), e))?;
            }
        }
        for (index, visual) in answer.visuals.iter().enumerate() {
            let VisualOperation { temp_id, visual_id, expected_revision, reason, visual } = visual;
            self.upsert_visual(temp_id.as_deref(), visual_id.as_deref(), *expected_revision, reason, visual)
                .map_err(|error| locate(format!("Visual {} (\"{}\")", index + 1, visual.title), error))?;
        }
        self.warnings(&answer.warnings)
    }

    fn upsert_visual(
        &mut self,
        temp_id: Option<&str>,
        visual_ref: Option<&str>,
        expected_revision: Option<i64>,
        reason: &str,
        proposed: &ProposedVisual,
    ) -> AppResult<()> {
        check::text("reason", reason, REASON_MAX)?;
        let owner = self.resolve(&proposed.owner_id, proposed.scope.into())?;
        let mut content = proposed.content();
        content.validate()?;
        content.resolve_refs(|reference| self.resolve(reference, Kind::Card))?;
        let existing = match (temp_id, visual_ref) {
            // Reuse before create: an owner's visual of the same type and title.
            (Some(_), None) => {
                visuals::find_equivalent(self.conn, proposed.scope, &owner, content.visual_type, &content.title)?
            }
            (None, Some(reference)) => Some(self.resolve(reference, Kind::Visual)?),
            _ => return Err(invalid("Give temp_id to create a visual, or visual_id to update one")),
        };
        let visual_id = match existing {
            None => {
                let (id, _) =
                    visuals::insert(self.conn, proposed.scope, &owner, &content, Some(reason), Some(self.run_id))?;
                self.changes.push(Change::Visual { id: id.clone() });
                id
            }
            Some(id) => {
                let current = visuals::current(self.conn, &id)?
                    .ok_or_else(|| not_found(format!("current version of visual {id}")))?;
                let title = &current.content.title;
                if visual_ref.is_some() {
                    let expected =
                        expected_revision.ok_or_else(|| invalid("expected_revision is required to update a visual"))?;
                    let seen = self.seen_revision(current.revision, current.run_id.as_deref());
                    if seen != expected {
                        return Err(AppError::Conflict(format!(
                            "The visual \"{title}\" is at revision {seen}, the proposal expected {expected}"
                        )));
                    }
                }
                if current.scope != proposed.scope || current.owner_id != owner {
                    return Err(invalid(format!(
                        "The visual \"{title}\" keeps its scope and owner: draw another visual instead"
                    )));
                }
                if current.content == content {
                    // Unchanged.
                } else if current.run_id.as_deref() == Some(self.run_id) {
                    visuals::rewrite_version(self.conn, &current.version_id, &content)?;
                } else {
                    let version_id = visuals::insert_version(
                        self.conn,
                        &id,
                        current.revision + 1,
                        &content,
                        Some(reason),
                        Some(self.run_id),
                    )?;
                    visuals::set_current(self.conn, &id, Some(&version_id))?;
                    self.changes.push(Change::VisualVersion {
                        visual_id: id.clone(),
                        version_id,
                        previous_version_id: current.version_id,
                    });
                }
                id
            }
        };
        if let Some(temp_id) = temp_id {
            self.bind(temp_id, visual_id);
        }
        Ok(())
    }

    // ---- the model's account ---------------------------------------------

    /// Where an extraction unit went. Its description and quote come from
    /// the extraction: the integration names the unit by id only.
    fn coverage(&self, entry: &CoverageInput) -> AppResult<CoverageEntry> {
        let unit = self
            .extracted
            .unit(&entry.knowledge_id)
            .ok_or_else(|| invalid("the knowledge_id is not one of the extraction's units"))?;
        check::max_items("target_ids", &entry.target_ids, TARGETS_MAX)?;
        let reason = entry.reason.as_deref().and_then(present);
        check::optional_text("reason", reason, REASON_MAX)?;
        if entry.disposition == CoverageDisposition::Ignored {
            if reason.is_none() || !entry.target_ids.is_empty() {
                return Err(invalid("an ignored unit has no target and says why it was ignored"));
            }
        } else if entry.target_ids.is_empty() {
            return Err(invalid("only an ignored unit may have no target"));
        }
        let mut target_ids: Vec<String> = Vec::with_capacity(entry.target_ids.len());
        for reference in &entry.target_ids {
            let id = self.any(reference)?;
            if !target_ids.contains(&id) {
                target_ids.push(id);
            }
        }
        Ok(CoverageEntry {
            knowledge_id: unit.id.clone(),
            description: unit.description.clone(),
            quote: self.extracted.quote_of(unit),
            disposition: entry.disposition,
            target_ids,
            reason: reason.map(str::to_string),
        })
    }

    fn warnings(&self, inputs: &[WarningInput]) -> AppResult<Vec<RunWarning>> {
        inputs
            .iter()
            .enumerate()
            .map(|(index, warning)| self.warning(warning).map_err(|e| locate(format!("Warning {}", index + 1), e)))
            .collect()
    }

    /// A warning may name the source and extraction units as well as entities.
    fn warning(&self, warning: &WarningInput) -> AppResult<RunWarning> {
        check::text("message", &warning.message, TEXT_MAX)?;
        check::max_items("entity_ids", &warning.entity_ids, TARGETS_MAX)?;
        let mut entity_ids: Vec<String> = Vec::with_capacity(warning.entity_ids.len());
        for reference in &warning.entity_ids {
            let id = if reference == self.source.id || self.extracted.is_unit(reference) {
                reference.clone()
            } else {
                self.any(reference)?
            };
            if !entity_ids.contains(&id) {
                entity_ids.push(id);
            }
        }
        Ok(RunWarning { kind: warning.kind, message: warning.message.clone(), entity_ids })
    }

    fn finish(self, coverage: Vec<CoverageEntry>, warnings: Vec<RunWarning>) -> AppResult<Outcome> {
        for card_id in &self.touched {
            search::index_card(self.conn, card_id)?;
        }
        let mut summary = ChangeSummary { evidence_added: self.evidence_added, ..Default::default() };
        for change in &self.changes {
            let subject = match change {
                Change::Subject { id } => {
                    summary.subjects_created += 1;
                    Some(id.clone())
                }
                Change::Zone { id } => {
                    summary.zones_created += 1;
                    structure::zone_subject(self.conn, id)?
                }
                Change::Card { id } => {
                    summary.cards_created += 1;
                    structure::card_subject(self.conn, id)?
                }
                Change::Version { card_id, .. } => {
                    summary.cards_updated += 1;
                    structure::card_subject(self.conn, card_id)?
                }
                Change::Membership { zone_id, .. } => {
                    summary.links_added += 1;
                    structure::zone_subject(self.conn, zone_id)?
                }
                Change::Move { from_zone_id, to_zone_id, .. } => {
                    summary.cards_moved += 1;
                    // Both places changed: the card left one and joined the other.
                    if let Some(id) = structure::zone_subject(self.conn, from_zone_id)? {
                        summary.touch_subject(&id);
                    }
                    structure::zone_subject(self.conn, to_zone_id)?
                }
                Change::Relation { .. } | Change::SubjectRelation { .. } => {
                    summary.links_added += 1;
                    None
                }
                Change::Visual { id } => {
                    summary.visuals_created += 1;
                    self.visual_subject(id)?
                }
                Change::VisualVersion { visual_id, .. } => {
                    summary.visuals_updated += 1;
                    self.visual_subject(visual_id)?
                }
            };
            if let Some(id) = subject {
                summary.touch_subject(&id);
            }
        }
        Ok(Outcome {
            changes: self.changes,
            summary,
            coverage,
            warnings,
            changed_zones: self.changed_zones,
            created: HashMap::new(),
            visuals_error: None,
        })
    }

    fn visual_subject(&self, visual_id: &str) -> AppResult<Option<String>> {
        let Some(visual) = visuals::current(self.conn, visual_id)? else { return Ok(None) };
        match visual.scope {
            VisualScope::Subject => Ok(Some(visual.owner_id)),
            VisualScope::Zone => structure::zone_subject(self.conn, &visual.owner_id),
            VisualScope::Card => structure::card_subject(self.conn, &visual.owner_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::payload::CardPayload;

    fn claim(text: &str, status: EpistemicStatus, evidence: &[&str]) -> Claim {
        Claim {
            text: text.into(),
            epistemic_status: status,
            evidence_ids: evidence.iter().map(|e| e.to_string()).collect(),
        }
    }

    fn current() -> CurrentVersion {
        CurrentVersion {
            version_id: "v1".into(),
            revision: 2,
            card_type: CardType::Decision,
            content: VersionContent {
                title: "Hyperlink color".into(),
                summary: "Blue or black, undecided.".into(),
                payload: CardPayload {
                    rationale: Some("Contrast matters.".into()),
                    claims: vec![
                        claim("Links are blue.", EpistemicStatus::Proposed, &["row_a"]),
                        claim("Links are black.", EpistemicStatus::Proposed, &["row_b"]),
                    ],
                    action: None,
                },
                epistemic_status: EpistemicStatus::Disputed,
                lifecycle_status: LifecycleStatus::Active,
                effective_date: None,
            },
            run_id: None,
        }
    }

    fn patch() -> CardPatch {
        CardPatch {
            card_id: "c".into(),
            expected_revision: 2,
            reason: "Decided.".into(),
            card_type: None,
            title: None,
            summary: None,
            rationale: None,
            epistemic_status: None,
            effective_date: None,
            action: None,
            add_claims: Vec::new(),
            change_claims: Vec::new(),
            remove_claims: Vec::new(),
        }
    }

    #[test]
    fn an_empty_patch_keeps_everything() {
        let content = patched(&current(), &patch()).unwrap();
        assert_eq!(content.title, "Hyperlink color");
        assert_eq!(content.rationale.as_deref(), Some("Contrast matters."));
        assert_eq!(content.claims, current().content.payload.claims);
        assert_eq!(content.epistemic_status, EpistemicStatus::Disputed);
    }

    #[test]
    fn a_patch_changes_fields_and_claims_and_keeps_their_evidence() {
        let mut decided = patch();
        decided.summary = Some("Links are blue.".into());
        decided.epistemic_status = Some(EpistemicStatus::Agreed);
        decided.remove_claims = vec![1];
        decided.change_claims = vec![super::super::proposal::ClaimChange {
            claim_index: 0,
            text: None,
            epistemic_status: Some(EpistemicStatus::Agreed),
            add_evidence_ids: vec!["ev_1".into(), "row_a".into()],
        }];
        decided.add_claims = vec![
            claim("Visited links are purple.", EpistemicStatus::Agreed, &["ev_2"]),
            // Restates a removed claim in the same words: it keeps its evidence.
            claim("Links are black.", EpistemicStatus::Reported, &["ev_3"]),
        ];
        let content = patched(&current(), &decided).unwrap();
        assert_eq!(content.summary, "Links are blue.");
        assert_eq!((content.title.as_str(), content.card_type), ("Hyperlink color", CardType::Decision));
        assert_eq!(
            content.claims,
            [
                claim("Links are blue.", EpistemicStatus::Agreed, &["row_a", "ev_1"]),
                claim("Visited links are purple.", EpistemicStatus::Agreed, &["ev_2"]),
                claim("Links are black.", EpistemicStatus::Reported, &["row_b", "ev_3"]),
            ]
        );
    }

    #[test]
    fn a_patch_names_only_claims_the_card_has() {
        let mut wrong = patch();
        wrong.remove_claims = vec![2];
        assert!(patched(&current(), &wrong).unwrap_err().to_string().contains("claim_index 2"));
        let mut both = patch();
        both.remove_claims = vec![0];
        both.change_claims = vec![super::super::proposal::ClaimChange {
            claim_index: 0,
            text: Some("x".into()),
            epistemic_status: None,
            add_evidence_ids: vec![],
        }];
        assert!(patched(&current(), &both).is_err());
    }
}
