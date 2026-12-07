//! The provider output contract (spec 6.4), versioned. Parsing is strict:
//! unknown operations and unknown fields are rejected.

use serde::{Deserialize, Serialize};

use crate::domain::payload::CardPayload;
use crate::domain::{CardType, EpistemicStatus, RelationKind, UpdateDisposition};
use crate::error::{invalid, AppResult};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Proposal {
    pub schema_version: u32,
    pub operations: Vec<Operation>,
}

/// A reference is either a `tempId` declared earlier in the same proposal or
/// a durable id the application gave the provider in its context.
pub type Ref = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Operation {
    CreateSubject {
        temp_id: String,
        title: String,
        #[serde(default)]
        description: Option<String>,
    },
    CreateZone {
        temp_id: String,
        subject_ref: Ref,
        title: String,
        #[serde(default)]
        description: Option<String>,
    },
    CreateCard {
        temp_id: String,
        zone_ref: Ref,
        #[serde(rename = "type")]
        card_type: CardType,
        title: String,
        summary: String,
        #[serde(default)]
        payload: Option<CardPayload>,
        epistemic_status: EpistemicStatus,
        #[serde(default)]
        effective_date: Option<String>,
        evidence: Vec<EvidenceInput>,
    },
    /// Full proposed content for a new revision, never a destructive patch.
    UpdateCard {
        card_ref: Ref,
        expected_revision: i64,
        disposition: UpdateDisposition,
        reason: String,
        title: String,
        summary: String,
        #[serde(default)]
        payload: Option<CardPayload>,
        epistemic_status: EpistemicStatus,
        #[serde(default)]
        effective_date: Option<String>,
        evidence: Vec<EvidenceInput>,
    },
    AddEvidence {
        card_ref: Ref,
        evidence: Vec<EvidenceInput>,
    },
    AddMembership {
        card_ref: Ref,
        zone_ref: Ref,
    },
    AddRelation {
        from_ref: Ref,
        to_ref: Ref,
        kind: RelationKind,
        #[serde(default)]
        inferred: bool,
        #[serde(default)]
        rationale: Option<String>,
    },
    AddSubjectRelation {
        from_ref: Ref,
        to_ref: Ref,
        kind: RelationKind,
        #[serde(default)]
        inferred: bool,
        #[serde(default)]
        rationale: Option<String>,
    },
    /// Shows a mechanism card's diagram as the subject's overview (level 2).
    SetSubjectOverview {
        subject_ref: Ref,
        card_ref: Ref,
    },
}

impl Operation {
    /// The wire name, for error messages.
    pub fn name(&self) -> &'static str {
        match self {
            Operation::CreateSubject { .. } => "create_subject",
            Operation::CreateZone { .. } => "create_zone",
            Operation::CreateCard { .. } => "create_card",
            Operation::UpdateCard { .. } => "update_card",
            Operation::AddEvidence { .. } => "add_evidence",
            Operation::AddMembership { .. } => "add_membership",
            Operation::AddRelation { .. } => "add_relation",
            Operation::AddSubjectRelation { .. } => "add_subject_relation",
            Operation::SetSubjectOverview { .. } => "set_subject_overview",
        }
    }
}

/// A verbatim quote from the current source. The application resolves it to
/// byte offsets; the model never supplies offsets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceInput {
    pub quote: String,
    #[serde(default)]
    pub locator_url: Option<String>,
    #[serde(default)]
    pub timestamp_label: Option<String>,
    /// Key of the alternative this quote supports (questions, disputes).
    #[serde(default)]
    pub supports: Option<String>,
}

/// Parses raw provider output. Anything but one JSON object in this schema
/// is a validation failure.
pub fn parse(raw: &str) -> AppResult<Proposal> {
    let proposal: Proposal = serde_json::from_str(raw.trim())
        .map_err(|e| invalid(format!("The extraction result is not a valid proposal: {e}")))?;
    if proposal.schema_version != SCHEMA_VERSION {
        return Err(invalid(format!(
            "Unsupported proposal schema version {} (expected {SCHEMA_VERSION})",
            proposal.schema_version
        )));
    }
    Ok(proposal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_spec_example() {
        let raw = r#"{"schemaVersion":1,"operations":[
            {"op":"create_subject","tempId":"s1","title":"Deal Service","description":"RTB core extraction"},
            {"op":"create_zone","tempId":"z1","subjectRef":"s1","title":"Architecture"},
            {"op":"create_card","tempId":"c1","zoneRef":"z1","type":"decision","title":"Domain list boundary",
             "summary":"Keep the domain list in RTB core initially.","epistemicStatus":"agreed",
             "evidence":[{"quote":"The domain list will be kept inside the RTB core for the first step"}]}]}"#;
        assert_eq!(parse(raw).unwrap().operations.len(), 3);
    }

    #[test]
    fn rejects_unknown_operations_fields_and_versions() {
        assert!(parse(r#"{"schemaVersion":1,"operations":[{"op":"drop_table"}]}"#).is_err());
        assert!(parse(
            r#"{"schemaVersion":1,"operations":[{"op":"create_subject","tempId":"s","title":"T","sql":"x"}]}"#
        )
        .is_err());
        assert!(parse(r#"{"schemaVersion":2,"operations":[]}"#).is_err());
        assert!(parse("Sure! Here is the JSON: {}").is_err());
    }
}
