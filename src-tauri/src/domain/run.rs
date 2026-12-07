//! What one integration run changed, in terms the UI can show
//! ("1 subject created · 6 zones · 14 cards") and act on (open the
//! affected subject), plus what the model reported alongside: how it
//! accounted for each piece of knowledge, and what it flagged.

use serde::{Deserialize, Serialize};

use super::{CoverageDisposition, PipelineStep, StepStatus, WarningKind};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    pub subjects_created: u32,
    pub zones_created: u32,
    pub cards_created: u32,
    pub cards_updated: u32,
    pub evidence_added: u32,
    pub links_added: u32,
    /// Cards whose primary zone changed (reclassified).
    #[serde(default)]
    pub cards_moved: u32,
    #[serde(default)]
    pub visuals_created: u32,
    #[serde(default)]
    pub visuals_updated: u32,
    /// Subjects whose knowledge changed, in the order they were first touched.
    #[serde(default)]
    pub subject_ids: Vec<String>,
}

impl ChangeSummary {
    pub fn touch_subject(&mut self, id: &str) {
        if !self.subject_ids.iter().any(|known| known == id) {
            self.subject_ids.push(id.to_string());
        }
    }
}

/// One knowledge unit the model found in the source and where it went.
/// Kept with the run for audit; `target_ids` are durable card ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageEntry {
    pub knowledge_id: String,
    pub description: String,
    pub quote: String,
    pub disposition: CoverageDisposition,
    pub target_ids: Vec<String>,
    pub reason: Option<String>,
}

/// Something the model wants the user to check: a possible duplicate, a
/// conflict, missing context. `entity_ids` are durable ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunWarning {
    pub kind: WarningKind,
    pub message: String,
    pub entity_ids: Vec<String>,
}

/// What one provider call consumed, as the provider reported it. Kept with
/// the run, so every capture shows what it cost.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// The model as configured (not the dated snapshot that answered).
    pub model: String,
    pub input_tokens: u64,
    /// Part of the input billed at the cheaper cached rate.
    pub cached_input_tokens: u64,
    /// Everything generated, reasoning included.
    pub output_tokens: u64,
    /// Part of the output spent reasoning, never shown.
    pub reasoning_tokens: u64,
    /// US dollars at list price; `None` when the model's price is unknown.
    pub estimated_cost_usd: Option<f64>,
}

/// One step of a run: sent to the capture dialog as it progresses, and kept
/// with the run once it ends, so a run shows what each step did and cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepReport {
    pub step: PipelineStep,
    pub status: StepStatus,
    /// What the step produced: knowledge units, changes, or visuals.
    #[serde(default)]
    pub count: Option<u32>,
    /// What the step's provider call consumed, when the provider reports it.
    /// Kept for a failed step too: a call can be billed and still fail.
    #[serde(default)]
    pub usage: Option<Usage>,
    #[serde(default)]
    pub error: Option<String>,
}

impl StepReport {
    pub fn new(step: PipelineStep, status: StepStatus) -> Self {
        StepReport { step, status, count: None, usage: None, error: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageCounts {
    pub created: u32,
    pub integrated: u32,
    pub already_known: u32,
    pub ignored: u32,
}

impl CoverageCounts {
    pub fn of(entries: &[CoverageEntry]) -> Self {
        let mut counts = CoverageCounts::default();
        for entry in entries {
            *match entry.disposition {
                CoverageDisposition::Created => &mut counts.created,
                CoverageDisposition::Integrated => &mut counts.integrated,
                CoverageDisposition::AlreadyKnown => &mut counts.already_known,
                CoverageDisposition::Ignored => &mut counts.ignored,
            } += 1;
        }
        counts
    }
}
