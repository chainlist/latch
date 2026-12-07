//! What a card revision says beyond its title and summary
//! (`card_versions.payload_json`): its claims, each with the evidence that
//! supports it, an optional rationale and, for actions, who and when.
//!
//! The same types read a proposal (snake_case field names, as the model
//! writes them) and are stored and sent to the webview in camelCase.

use serde::{Deserialize, Serialize};

use super::limits::*;
use super::{check, ActionStatus, EpistemicStatus};
use crate::error::{invalid, AppResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardPayload {
    /// Why, when the source says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    #[serde(default)]
    pub claims: Vec<Claim>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionDetails>,
}

/// One assertion with its own status, so a card that mixes an agreed point
/// and a proposal never looks wholly agreed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Claim {
    pub text: String,
    #[serde(alias = "epistemic_status")]
    pub epistemic_status: EpistemicStatus,
    /// In a proposal: temporary or existing evidence ids. Once stored: ids of
    /// evidence rows of the same revision.
    #[serde(alias = "evidence_ids")]
    pub evidence_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionDetails {
    /// People or teams exactly as the source names them.
    #[serde(default)]
    pub assignees: Vec<String>,
    #[serde(default, alias = "due_date")]
    pub due_date: Option<String>,
    /// A relative or ambiguous date as written ("next sprint").
    #[serde(default, alias = "due_date_text")]
    pub due_date_text: Option<String>,
    /// Never inferred from an elapsed due date.
    pub status: ActionStatus,
}

impl CardPayload {
    /// Checks shape and sizes. Evidence references are checked when they
    /// are resolved (`integration::integrate`).
    pub fn validate(&self) -> AppResult<()> {
        check::optional_text("rationale", self.rationale.as_deref(), TEXT_MAX)?;
        check::some_items("claims", &self.claims, CLAIMS_MAX)?;
        for claim in &self.claims {
            check::text("claim text", &claim.text, TEXT_MAX)?;
            if claim.evidence_ids.is_empty() {
                return Err(invalid(format!("The claim \"{}\" has no evidence", preview(&claim.text))));
            }
            check::max_items("claim evidence_ids", &claim.evidence_ids, EVIDENCE_PER_CLAIM_MAX)?;
        }
        if let Some(action) = &self.action {
            check::max_items("action assignees", &action.assignees, ASSIGNEES_MAX)?;
            for assignee in &action.assignees {
                check::text("action assignee", assignee, LABEL_MAX)?;
            }
            check::optional_date("action due_date", action.due_date.as_deref())?;
            check::optional_text("action due_date_text", action.due_date_text.as_deref(), LABEL_MAX)?;
        }
        Ok(())
    }

    /// The prose a search should find: rationale, claims, assignees and dates.
    pub fn searchable_text(&self) -> impl Iterator<Item = &str> {
        let action = self.action.iter().flat_map(|a| a.assignees.iter().chain(&a.due_date_text));
        self.rationale.iter().chain(self.claims.iter().map(|c| &c.text)).chain(action).map(String::as_str)
    }
}

/// The start of a long text, for error messages.
pub fn preview(text: &str) -> String {
    let mut short: String = text.chars().take(60).collect();
    if short.len() < text.len() {
        short.push_str("...");
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(evidence: &[&str]) -> Claim {
        Claim {
            text: "The maximum score is 215.".into(),
            epistemic_status: EpistemicStatus::Reported,
            evidence_ids: evidence.iter().map(|id| id.to_string()).collect(),
        }
    }

    #[test]
    fn every_claim_needs_evidence() {
        assert!(CardPayload { claims: vec![claim(&["tmp_e1"])], ..Default::default() }.validate().is_ok());
        assert!(CardPayload { claims: vec![claim(&[])], ..Default::default() }.validate().is_err());
        assert!(CardPayload::default().validate().is_err());
    }

    #[test]
    fn reads_the_model_and_the_stored_spelling() {
        let wire: Claim =
            serde_json::from_str(r#"{"text":"t","epistemic_status":"agreed","evidence_ids":["tmp_e1"]}"#).unwrap();
        let stored: Claim =
            serde_json::from_str(r#"{"text":"t","epistemicStatus":"agreed","evidenceIds":["tmp_e1"]}"#).unwrap();
        assert_eq!(wire, stored);
        assert!(serde_json::to_string(&wire).unwrap().contains("\"evidenceIds\""));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let parsed: Result<CardPayload, _> = serde_json::from_str(r#"{"claims":[],"script":"<b>x</b>"}"#);
        assert!(parsed.is_err());
    }

    #[test]
    fn action_dates_are_iso() {
        let mut payload = CardPayload { claims: vec![claim(&["tmp_e1"])], ..Default::default() };
        payload.action = Some(ActionDetails {
            assignees: vec!["Tech lead".into()],
            due_date: Some("next week".into()),
            due_date_text: None,
            status: ActionStatus::Open,
        });
        assert!(payload.validate().is_err());
        payload.action.as_mut().unwrap().due_date = Some("2026-12-14".into());
        assert!(payload.validate().is_ok());
    }
}
