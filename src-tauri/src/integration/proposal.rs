//! The provider output contract, version 3.0: one answer per pipeline step,
//! as `provider/prompts/` asks for and `provider/knowledge-integration.schema.json`
//! describes (one root per step). These types mirror that schema field for
//! field (the schema tests prove they accept everything it allows). Parsing
//! is strict: unknown operations and unknown fields are rejected.
//!
//! 1. [`ExtractionAnswer`]: the knowledge units of the source and the
//!    verbatim excerpts that support them, with ids (`ev_1`, `ev_2`...).
//! 2. [`IntegrationAnswer`]: where each unit goes in the map. It cites
//!    excerpts by id and never copies them; it revises a card with a patch
//!    ([`CardPatch`]), not its whole content.
//! 3. [`VisualsAnswer`]: overview visuals for the zones whose cards changed.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::domain::payload::{ActionDetails, CardPayload, Claim};
use crate::domain::visual::{VisualContent, VisualDatum, VisualEdge, VisualGroup, VisualNode};
use crate::domain::{
    CardType, CoverageDisposition, EpistemicStatus, LifecycleStatus, RelationKind, VisualScope, VisualState,
    VisualType, WarningKind,
};
use crate::error::{invalid, AppResult};

pub use crate::domain::SCHEMA_VERSION;

/// Step 1: what the source holds, with the excerpts that show it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtractionAnswer {
    pub schema_version: String,
    /// The id of the source being integrated, as given in the input.
    pub source_id: String,
    pub evidence: Vec<EvidenceInput>,
    pub units: Vec<UnitInput>,
}

/// A verbatim excerpt of the current source. The application resolves it to
/// byte offsets; the model never supplies offsets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceInput {
    /// `ev_1`, `ev_2`...: the integration step cites the excerpt by it.
    pub id: String,
    pub quote: String,
    /// A timestamp such as "00:12:40", only when the source gives one.
    #[serde(default)]
    pub timestamp: Option<String>,
    /// A link to the exact place in a recording or document, only when supplied.
    #[serde(default)]
    pub url: Option<String>,
}

/// One independently useful piece of knowledge in the source.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitInput {
    /// `k_1`, `k_2`...: the integration step accounts for the unit by it.
    pub id: String,
    pub description: String,
    pub evidence_ids: Vec<String>,
}

/// Step 2: the changes to the map, with the model's account of where each
/// unit went (coverage) and what it is unsure of (warnings).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegrationAnswer {
    pub schema_version: String,
    pub source_id: String,
    pub operations: Vec<Operation>,
    pub coverage: Vec<CoverageInput>,
    pub warnings: Vec<WarningInput>,
}

/// References are temporary ids declared in the same answer, evidence ids
/// of the extraction, or durable ids the application gave in its input.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    CreateSubject {
        temp_id: String,
        title: String,
        description: String,
    },
    CreateZone {
        temp_id: String,
        subject_id: String,
        title: String,
        description: String,
    },
    CreateCard {
        temp_id: String,
        primary_zone_id: String,
        content: CardContent,
    },
    /// What changes in an existing card; the application writes the whole
    /// new revision.
    UpdateCard(CardPatch),
    /// More support for one claim of a card.
    AddEvidence {
        card_id: String,
        claim_index: i64,
        #[serde(default)]
        expected_revision: Option<i64>,
        evidence_ids: Vec<String>,
    },
    /// Shows a card in another zone too; it keeps its primary zone.
    AddMembership {
        card_id: String,
        zone_id: String,
        reason: String,
    },
    /// Makes another zone the card's primary one, for a card that was
    /// placed before its context was known. It leaves its old primary zone;
    /// id, revisions, evidence and relations stay.
    MoveCard {
        card_id: String,
        zone_id: String,
        reason: String,
    },
    AddRelation {
        from_card_id: String,
        to_card_id: String,
        kind: RelationKind,
        inferred: bool,
        rationale: String,
        evidence_ids: Vec<String>,
    },
    AddSubjectRelation {
        from_subject_id: String,
        to_subject_id: String,
        kind: RelationKind,
        inferred: bool,
        rationale: String,
        evidence_ids: Vec<String>,
    },
}

impl Operation {
    /// The wire name, for error messages.
    pub fn name(&self) -> &'static str {
        match self {
            Operation::CreateSubject { .. } => "create_subject",
            Operation::CreateZone { .. } => "create_zone",
            Operation::CreateCard { .. } => "create_card",
            Operation::UpdateCard(_) => "update_card",
            Operation::AddEvidence { .. } => "add_evidence",
            Operation::AddMembership { .. } => "add_membership",
            Operation::MoveCard { .. } => "move_card",
            Operation::AddRelation { .. } => "add_relation",
            Operation::AddSubjectRelation { .. } => "add_subject_relation",
        }
    }
}

/// A new card as the model writes it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardContent {
    pub card_type: CardType,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub rationale: Option<String>,
    pub epistemic_status: EpistemicStatus,
    pub lifecycle_status: LifecycleStatus,
    #[serde(default)]
    pub effective_date: Option<String>,
    pub claims: Vec<Claim>,
    #[serde(default)]
    pub action: Option<ActionDetails>,
}

impl CardContent {
    /// The part stored as the revision's payload. Claims still cite
    /// evidence by reference.
    pub fn payload(&self) -> CardPayload {
        CardPayload { rationale: self.rationale.clone(), claims: self.claims.clone(), action: self.action.clone() }
    }
}

/// The changes to an existing card. A null field keeps its current value,
/// so a field can be replaced but never cleared; claims not named keep
/// their text, status and evidence. Nothing is lost: the revision it
/// replaces stays in the card's history.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardPatch {
    pub card_id: String,
    pub expected_revision: i64,
    pub reason: String,
    #[serde(default)]
    pub card_type: Option<CardType>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub epistemic_status: Option<EpistemicStatus>,
    #[serde(default)]
    pub effective_date: Option<String>,
    #[serde(default)]
    pub action: Option<ActionDetails>,
    /// New claims, after the ones the card keeps.
    pub add_claims: Vec<Claim>,
    pub change_claims: Vec<ClaimChange>,
    /// Indexes (in the current revision) of claims the new revision no
    /// longer holds, for an explicit replacement.
    pub remove_claims: Vec<i64>,
}

/// A change to one existing claim. Its evidence is kept and added to.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimChange {
    /// The claim's index in the current revision.
    pub claim_index: i64,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub epistemic_status: Option<EpistemicStatus>,
    pub add_evidence_ids: Vec<String>,
}

/// Where one knowledge unit of the extraction went.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverageInput {
    pub knowledge_id: String,
    pub disposition: CoverageDisposition,
    pub target_ids: Vec<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarningInput {
    pub kind: WarningKind,
    pub message: String,
    pub entity_ids: Vec<String>,
}

/// Step 3: visuals created or revised for the zones whose cards changed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualsAnswer {
    pub schema_version: String,
    pub source_id: String,
    pub visuals: Vec<VisualOperation>,
    pub warnings: Vec<WarningInput>,
}

impl VisualsAnswer {
    /// What a run applies when the visuals step is not needed.
    pub fn none(source_id: &str) -> Self {
        VisualsAnswer {
            schema_version: SCHEMA_VERSION.into(),
            source_id: source_id.into(),
            visuals: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

/// Creates a visual (`temp_id`) or revises one (`visual_id` and
/// `expected_revision`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualOperation {
    #[serde(default)]
    pub temp_id: Option<String>,
    #[serde(default)]
    pub visual_id: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<i64>,
    pub reason: String,
    pub visual: ProposedVisual,
}

/// A visual as the model writes it: its owner, then what it draws.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposedVisual {
    pub title: String,
    pub scope: VisualScope,
    pub owner_id: String,
    #[serde(rename = "type")]
    pub visual_type: VisualType,
    pub state: VisualState,
    pub conceptual: bool,
    pub knowledge_refs: Vec<String>,
    pub nodes: Vec<VisualNode>,
    pub edges: Vec<VisualEdge>,
    pub groups: Vec<VisualGroup>,
    pub data: Vec<VisualDatum>,
}

impl ProposedVisual {
    pub fn content(&self) -> VisualContent {
        VisualContent {
            title: self.title.clone(),
            visual_type: self.visual_type,
            state: self.state,
            conceptual: self.conceptual,
            knowledge_refs: self.knowledge_refs.clone(),
            nodes: self.nodes.clone(),
            edges: self.edges.clone(),
            groups: self.groups.clone(),
            data: self.data.clone(),
        }
    }
}

/// The answers of the three steps, versioned alike.
pub trait Answer: DeserializeOwned {
    /// What the answer is, for error messages.
    const WHAT: &'static str;
    fn schema_version(&self) -> &str;
}

impl Answer for ExtractionAnswer {
    const WHAT: &'static str = "extraction";
    fn schema_version(&self) -> &str {
        &self.schema_version
    }
}

impl Answer for IntegrationAnswer {
    const WHAT: &'static str = "integration";
    fn schema_version(&self) -> &str {
        &self.schema_version
    }
}

impl Answer for VisualsAnswer {
    const WHAT: &'static str = "visuals";
    fn schema_version(&self) -> &str {
        &self.schema_version
    }
}

/// Parses one step's raw provider output. Anything but one JSON object in
/// that step's schema is a validation failure.
pub fn parse<T: Answer>(raw: &str) -> AppResult<T> {
    let answer: T = serde_json::from_str(raw.trim())
        .map_err(|e| invalid(format!("The {} result does not follow the contract: {e}", T::WHAT)))?;
    if answer.schema_version() != SCHEMA_VERSION {
        return Err(invalid(format!(
            "Unsupported {} schema version \"{}\" (expected \"{SCHEMA_VERSION}\")",
            T::WHAT,
            answer.schema_version()
        )));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integration(operations: &str) -> String {
        format!(r#"{{"schema_version":"3.0","source_id":"src","operations":{operations},"coverage":[],"warnings":[]}}"#)
    }

    #[test]
    fn parses_a_card_with_claims() {
        let raw = integration(
            r#"[{"type":"create_subject","temp_id":"tmp_s","title":"Deal Service","description":"RTB core extraction"},
                {"type":"create_zone","temp_id":"tmp_z","subject_id":"tmp_s","title":"Architecture","description":"Boundaries"},
                {"type":"create_card","temp_id":"tmp_c","primary_zone_id":"tmp_z","content":{
                  "card_type":"decision","title":"Domain list boundary","summary":"Keep the domain list in RTB core.",
                  "rationale":null,"epistemic_status":"agreed","lifecycle_status":"active","effective_date":null,
                  "claims":[{"text":"The domain list stays in RTB core.","epistemic_status":"agreed","evidence_ids":["ev_1"]}],
                  "action":null}}]"#,
        );
        let parsed: IntegrationAnswer = parse(&raw).unwrap();
        assert_eq!(parsed.operations.len(), 3);
        assert_eq!(parsed.operations[2].name(), "create_card");
    }

    #[test]
    fn parses_a_patch() {
        let raw = integration(
            r#"[{"type":"update_card","card_id":"c1","expected_revision":2,"reason":"Agreed in the follow-up.",
                 "card_type":null,"title":null,"summary":"Now agreed.","rationale":null,"epistemic_status":"agreed",
                 "effective_date":null,"action":null,"add_claims":[],"remove_claims":[],
                 "change_claims":[{"claim_index":0,"text":null,"epistemic_status":"agreed","add_evidence_ids":["ev_2"]}]}]"#,
        );
        let parsed: IntegrationAnswer = parse(&raw).unwrap();
        let Operation::UpdateCard(patch) = &parsed.operations[0] else { panic!("not a patch") };
        assert_eq!((patch.summary.as_deref(), patch.title.as_deref()), (Some("Now agreed."), None));
        assert_eq!(patch.change_claims[0].add_evidence_ids, ["ev_2"]);
    }

    #[test]
    fn rejects_unknown_operations_fields_and_versions() {
        let fails = |raw: String| parse::<IntegrationAnswer>(&raw).is_err();
        assert!(fails(integration(r#"[{"type":"drop_table"}]"#)));
        assert!(fails(integration(
            r#"[{"type":"create_subject","temp_id":"s","title":"T","description":"D","sql":"x"}]"#
        )));
        // Visuals belong to their own step.
        assert!(fails(integration(r#"[{"type":"upsert_visual"}]"#)));
        assert!(fails(integration("[]").replace("\"3.0\"", "\"2.0\"")));
        assert!(fails("Sure! Here is the JSON: {}".into()));
        let extraction = r#"{"schema_version":"3.0","source_id":"s","evidence":[],"units":[],"operations":[]}"#;
        assert!(parse::<ExtractionAnswer>(extraction).is_err());
    }
}
