//! Capture to knowledge (spec 3.1 and 6.1): store the immutable source, then
//! run three provider steps and apply what they propose as one run.
//!
//! 1. Extraction: the source alone, to knowledge units and verbatim
//!    excerpts. Every quote is resolved against the source right away, so a
//!    bad one fails the run before the next step is paid for.
//! 2. Integration: the units against a bounded context of the map, to
//!    operations. They are rehearsed in a transaction that is rolled back,
//!    which validates them and tells which zones' cards change.
//! 3. Visuals: only when some zone's cards change, the affected zones as
//!    step 2 leaves them, to visuals.
//!
//! Then one transaction applies steps 2 and 3 and completes the run, so the
//! run is undone as a whole. Steps 1 and 2 must succeed or the run fails
//! (the source is kept, the run can be retried). Step 3 cannot fail the run:
//! cards are the knowledge, visuals summarize it, and failing would throw
//! away the paid steps. Invalid visuals are rolled back alone and the step
//! is reported failed.
//!
//! Each step is reported as it starts and ends (`StepReport`), and recorded
//! with the run as it ends, with what it consumed. The database lock is
//! never held while the provider works, so a slow provider never blocks
//! reading the map.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::context;
use super::extraction::{self, Extracted};
use super::integrate::{integrate, Plan, SourceRef};
use super::proposal::{self, Answer, ExtractionAnswer, IntegrationAnswer, VisualsAnswer};
use super::undo;
use super::visual_context::{self, AffectedMap};
use crate::domain::limits::{LABEL_MAX, RAW_TEXT_MAX, TITLE_MAX};
use crate::domain::run::{ChangeSummary, CoverageCounts, CoverageEntry, RunWarning, StepReport, Usage};
use crate::domain::{check, CoverageDisposition, PipelineStep, RunStatus, StepStatus};
use crate::error::{invalid, AppError, AppResult};
use crate::provider::{prompt, SourceInput, StepRequest};
use crate::repo::reset;
use crate::repo::runs::{self, Completion, RunRecord};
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
    /// How the knowledge units the model found in the source were handled.
    pub coverage: CoverageCounts,
    /// The units it left out on purpose, with its reasons.
    pub ignored: Vec<CoverageEntry>,
    /// What the model was unsure of: worth a look.
    pub warnings: Vec<RunWarning>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    /// What each provider step did, with the tokens it consumed and their
    /// estimated cost when the provider reports them (none for the sample
    /// map). The run's total is their sum.
    pub steps: Vec<StepReport>,
}

impl From<RunRecord> for RunView {
    fn from(run: RunRecord) -> Self {
        let coverage = CoverageCounts::of(&run.coverage);
        let ignored = run.coverage.into_iter().filter(|e| e.disposition == CoverageDisposition::Ignored).collect();
        RunView {
            id: run.id,
            source_id: run.source_id,
            status: run.status,
            summary: run.summary,
            coverage,
            ignored,
            warnings: run.warnings,
            error: run.error,
            created_at: run.created_at,
            completed_at: run.completed_at,
            steps: run.steps,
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

/// Told of each step as it starts and as it ends.
pub type Progress<'a> = &'a dyn Fn(&StepReport);

pub fn capture(services: &Services, input: CaptureInput) -> AppResult<CaptureOutcome> {
    capture_reporting(services, input, &|_| {})
}

pub fn capture_reporting(
    services: &Services,
    input: CaptureInput,
    progress: Progress<'_>,
) -> AppResult<CaptureOutcome> {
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
        Some(process(services, &source_id, progress)?)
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
    retry_reporting(services, run_id, &|_| {})
}

pub fn retry_reporting(services: &Services, run_id: &str, progress: Progress<'_>) -> AppResult<RunView> {
    let run = services.db.read(|c| runs::get(c, run_id))?;
    if run.status != RunStatus::Failed {
        return Err(AppError::Conflict("Only a failed integration can be retried".into()));
    }
    process(services, &run.source_id, progress)
}

pub fn undo(services: &Services, run_id: &str) -> AppResult<RunView> {
    services.db.write(|tx| {
        undo::undo(tx, run_id)?;
        runs::get(tx, run_id).map(RunView::from)
    })
}

/// Testing only: erases every capture and all knowledge, keeping settings
/// (`repo::reset`). Nothing is left in the file to recover.
pub fn erase_everything(services: &Services) -> AppResult<()> {
    services.db.write(|tx| reset::erase_all(tx))?;
    services.db.read(reset::purge)
}

/// The run an Undo action would revert, if any.
pub fn latest_undoable(services: &Services) -> AppResult<Option<RunView>> {
    Ok(services.db.read(runs::latest_completed)?.map(RunView::from))
}

/// Runs one integration attempt. Provider and validation failures are
/// recorded on the run (retryable) rather than returned as errors.
fn process(services: &Services, source_id: &str, progress: Progress<'_>) -> AppResult<RunView> {
    let run_id = services.db.write(|tx| runs::insert(tx, source_id))?;
    let mut steps = Steps { services, run_id: &run_id, progress, reports: Vec::new() };
    if let Err(error) = run_steps(services, source_id, &mut steps) {
        services.db.write(|tx| runs::fail(tx, &run_id, &error.to_string()))?;
    }
    services.db.read(|c| runs::get(c, &run_id)).map(RunView::from)
}

/// The steps of one run so far: reported as they start and end, recorded
/// with the run as they end.
struct Steps<'a> {
    services: &'a Services,
    run_id: &'a str,
    progress: Progress<'a>,
    reports: Vec<StepReport>,
}

impl Steps<'_> {
    fn start(&self, step: PipelineStep) {
        (self.progress)(&StepReport::new(step, StepStatus::Running));
    }

    /// Records a step that ended, in its own transaction: what was billed
    /// stays on record whatever happens next.
    fn end(&mut self, report: StepReport) -> AppResult<()> {
        self.reports.push(report);
        self.services.db.write(|tx| runs::record_steps(tx, self.run_id, &self.reports))?;
        self.report_last();
        Ok(())
    }

    fn report_last(&self) {
        if let Some(last) = self.reports.last() {
            (self.progress)(last);
        }
    }

    /// Records a failed step and hands its error on, to fail the run.
    fn fail<T>(&mut self, step: PipelineStep, usage: Option<Usage>, error: AppError) -> AppResult<T> {
        self.end(StepReport { usage, error: Some(error.to_string()), ..StepReport::new(step, StepStatus::Failed) })?;
        Err(error)
    }
}

/// One provider call and its parsed answer. The usage is returned either way:
/// a call can be billed and still fail.
fn ask<T: Answer>(services: &Services, request: &StepRequest<'_>) -> (Option<Usage>, AppResult<T>) {
    let attempt = services.provider.answer(request);
    (attempt.usage, attempt.answer.and_then(|raw| proposal::parse(&raw)))
}

fn run_steps(services: &Services, source_id: &str, steps: &mut Steps<'_>) -> AppResult<()> {
    let source = services.db.read(|c| sources::for_run(c, source_id))?;
    let input = SourceInput {
        id: source_id,
        title: source.title.as_deref(),
        event_date: source.event_date.as_deref(),
        raw_text: &source.raw_text,
        url: source.url.as_deref(),
    };
    let source_ref = SourceRef { id: source_id, text: &source.raw_text };
    let request = |step, input| StepRequest { step, source_text: &source.raw_text, input };

    // Step 1: extraction.
    steps.start(PipelineStep::Extraction);
    let (usage, answer) =
        ask::<ExtractionAnswer>(services, &request(PipelineStep::Extraction, prompt::extraction_input(&input)));
    let resolved = answer.and_then(|answer| Ok((extraction::resolve(source_ref, &answer)?, answer)));
    let (extracted, extraction) = match resolved {
        Ok(done) => done,
        Err(error) => return steps.fail(PipelineStep::Extraction, usage, error),
    };
    steps.end(StepReport {
        count: Some(extracted.units.len() as u32),
        usage,
        ..StepReport::new(PipelineStep::Extraction, StepStatus::Done)
    })?;

    // Step 2: integration, rehearsed.
    steps.start(PipelineStep::Integration);
    let knowledge = services.db.read(|c| context::build(c, &source.raw_text))?;
    let step_input = prompt::integration_input(&input, &extracted.for_integration(), &knowledge)?;
    drop(knowledge);
    let (usage, answer) = ask::<IntegrationAnswer>(services, &request(PipelineStep::Integration, step_input));
    let rehearsed =
        answer.and_then(|answer| Ok((rehearse(services, steps.run_id, source_ref, &extracted, &answer)?, answer)));
    let ((summary, affected), integration) = match rehearsed {
        Ok(done) => done,
        Err(error) => return steps.fail(PipelineStep::Integration, usage, error),
    };
    steps.end(StepReport {
        count: Some(summary.cards_created + summary.cards_updated),
        usage,
        ..StepReport::new(PipelineStep::Integration, StepStatus::Done)
    })?;

    // Step 3: visuals, only for zones whose cards change.
    let (usage, visuals) = match &affected {
        None => (None, None),
        Some(affected) => {
            steps.start(PipelineStep::Visuals);
            let (usage, answer) = match prompt::visuals_input(&input, affected) {
                Ok(step_input) => ask::<VisualsAnswer>(services, &request(PipelineStep::Visuals, step_input)),
                Err(error) => (None, Err(error)),
            };
            (usage, Some(answer))
        }
    };

    // Steps 2 and 3 applied as one run.
    let applied = services.db.write(|tx| {
        let plan = Plan {
            extracted: &extracted,
            integration: &integration,
            visuals: visuals.as_ref().and_then(|answer| answer.as_ref().ok()),
        };
        let outcome = integrate(tx, steps.run_id, source_ref, plan)?;
        let report = match (&visuals, outcome.visuals_error) {
            (None, _) => StepReport::new(PipelineStep::Visuals, StepStatus::Skipped),
            (Some(Err(error)), _) => failed_visuals(usage.clone(), error),
            (Some(Ok(_)), Some(error)) => failed_visuals(usage.clone(), &error),
            (Some(Ok(_)), None) => StepReport {
                count: Some(outcome.summary.visuals_created + outcome.summary.visuals_updated),
                usage: usage.clone(),
                ..StepReport::new(PipelineStep::Visuals, StepStatus::Done)
            },
        };
        let mut reports = steps.reports.clone();
        reports.push(report.clone());
        runs::record_steps(tx, steps.run_id, &reports)?;
        let answers = json!({
            "extraction": extraction,
            "integration": integration,
            "visuals": visuals.as_ref().and_then(|answer| answer.as_ref().ok()),
        });
        let done = Completion {
            proposal_json: &answers.to_string(),
            changes_json: &serde_json::to_string(&outcome.changes)?,
            summary: &outcome.summary,
            coverage: &outcome.coverage,
            warnings: &outcome.warnings,
        };
        runs::complete(tx, steps.run_id, &done)?;
        Ok(report)
    });
    match applied {
        Ok(report) => {
            steps.reports.push(report);
            steps.report_last();
            Ok(())
        }
        // The run fails. If visuals were drawn, what they cost stays on record.
        Err(error) => {
            if visuals.is_some() {
                let report = failed_visuals(usage, &error);
                steps.end(report)?;
            }
            Err(error)
        }
    }
}

fn failed_visuals(usage: Option<Usage>, error: &AppError) -> StepReport {
    StepReport { usage, error: Some(error.to_string()), ..StepReport::new(PipelineStep::Visuals, StepStatus::Failed) }
}

/// Applies the integration in a transaction that is always rolled back: the
/// same validation as the real apply, and the zones whose cards it changes,
/// as the visuals step must see them (`None` when no zone changes).
fn rehearse(
    services: &Services,
    run_id: &str,
    source: SourceRef<'_>,
    extracted: &Extracted,
    integration: &IntegrationAnswer,
) -> AppResult<(ChangeSummary, Option<AffectedMap>)> {
    services.db.rehearse(|tx| {
        let outcome = integrate(tx, run_id, source, Plan { extracted, integration, visuals: None })?;
        let affected = match outcome.changed_zones.is_empty() {
            true => None,
            false => Some(visual_context::build(tx, &outcome.changed_zones, &outcome.created)?),
        };
        Ok((outcome.summary, affected))
    })
}
