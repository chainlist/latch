//! Capture to knowledge (spec 3.1 and 6.1):
//! store the immutable source, build a bounded context, ask the provider,
//! validate and apply the proposal atomically, record the run.
//!
//! The database lock is never held while the provider works, so a slow
//! provider never blocks reading the map.

use serde::{Deserialize, Serialize};

use super::context;
use super::integrate::{integrate, SourceRef};
use super::proposal;
use super::undo;
use crate::domain::limits::{LABEL_MAX, RAW_TEXT_MAX, TITLE_MAX};
use crate::domain::run::ChangeSummary;
use crate::domain::{check, RunStatus};
use crate::error::{invalid, AppError, AppResult};
use crate::provider::ProposalRequest;
use crate::repo::runs::{self, RunRecord};
use crate::repo::sources::{self, NewSource};
use crate::services::Services;
use crate::util::content_hash;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureInput {
    pub text: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub event_date: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    pub id: String,
    pub source_id: String,
    pub status: RunStatus,
    pub summary: ChangeSummary,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

impl From<RunRecord> for RunView {
    fn from(run: RunRecord) -> Self {
        RunView {
            id: run.id,
            source_id: run.source_id,
            status: run.status,
            summary: run.summary,
            error: run.error,
            created_at: run.created_at,
            completed_at: run.completed_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureOutcome {
    pub source_id: String,
    /// The exact same text was captured before: nothing new was processed.
    pub duplicate: bool,
    pub run: Option<RunView>,
}

pub fn capture(services: &Services, input: CaptureInput) -> AppResult<CaptureOutcome> {
    validate(&input)?;
    let hash = content_hash(&input.text);
    // The source is safe on disk before any processing starts.
    let (source_id, duplicate) = services.db.write(|tx| match sources::find_by_hash(tx, &hash)? {
        Some(id) => Ok((id, true)),
        None => {
            let source = NewSource {
                title: input.title.as_deref().map(str::trim).filter(|t| !t.is_empty()),
                event_date: input.event_date.as_deref(),
                raw_text: &input.text,
                content_hash: &hash,
                external_id: input.external_id.as_deref(),
                source_url: input.source_url.as_deref(),
            };
            Ok((sources::insert(tx, &source)?, false))
        }
    })?;
    let run = if duplicate {
        services.db.read(|c| runs::latest_for_source(c, &source_id))?.map(RunView::from)
    } else {
        Some(process(services, &source_id)?)
    };
    Ok(CaptureOutcome { source_id, duplicate, run })
}

fn validate(input: &CaptureInput) -> AppResult<()> {
    if input.text.trim().is_empty() {
        return Err(invalid("Paste some text to capture"));
    }
    if input.text.len() > RAW_TEXT_MAX {
        return Err(invalid(format!("A capture is limited to {} MB of text", RAW_TEXT_MAX / 1_000_000)));
    }
    check::optional_text("title", input.title.as_deref().filter(|t| !t.trim().is_empty()), TITLE_MAX)?;
    check::optional_date("date", input.event_date.as_deref())?;
    check::optional_url("source link", input.source_url.as_deref())?;
    check::optional_text("external id", input.external_id.as_deref(), LABEL_MAX * 2)
}

/// Starts a new run for a source whose last run failed.
pub fn retry(services: &Services, run_id: &str) -> AppResult<RunView> {
    let run = services.db.read(|c| runs::get(c, run_id))?;
    if run.status != RunStatus::Failed {
        return Err(AppError::Conflict("Only a failed integration can be retried".into()));
    }
    process(services, &run.source_id)
}

pub fn undo(services: &Services, run_id: &str) -> AppResult<RunView> {
    services.db.write(|tx| {
        undo::undo(tx, run_id)?;
        runs::get(tx, run_id).map(RunView::from)
    })
}

/// The run an Undo action would revert, if any.
pub fn latest_undoable(services: &Services) -> AppResult<Option<RunView>> {
    Ok(services.db.read(runs::latest_completed)?.map(RunView::from))
}

/// Runs one integration attempt. Provider and validation failures are
/// recorded on the run (retryable) rather than returned as errors.
fn process(services: &Services, source_id: &str) -> AppResult<RunView> {
    let run_id = services.db.write(|tx| runs::insert(tx, source_id))?;
    if let Err(error) = propose_and_apply(services, source_id, &run_id) {
        services.db.write(|tx| runs::fail(tx, &run_id, &error.to_string()))?;
    }
    services.db.read(|c| runs::get(c, &run_id)).map(RunView::from)
}

fn propose_and_apply(services: &Services, source_id: &str, run_id: &str) -> AppResult<()> {
    let (text, title) = services.db.read(|c| sources::text_and_title(c, source_id))?;
    let context = services.db.read(|c| context::build(c, &text))?;
    let request = ProposalRequest { source_title: title.as_deref(), source_text: &text, context: &context };
    let raw = services.provider.propose(&request)?;
    let proposal = proposal::parse(&raw)?;
    services.db.write(|tx| {
        let outcome = integrate(tx, run_id, SourceRef { id: source_id, text: &text }, &proposal)?;
        runs::complete(
            tx,
            run_id,
            &serde_json::to_string(&proposal)?,
            &serde_json::to_string(&outcome.changes)?,
            &outcome.summary,
        )
    })
}
