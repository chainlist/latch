//! Capture, retry, undo, the sample map, and erasing everything (testing).

use tauri::ipc::Channel;
use tauri::State;

use super::run;
use crate::domain::run::StepReport;
use crate::error::AppResult;
use crate::fixtures;
use crate::integration::pipeline::{self, CaptureInput, CaptureOutcome, RunView};
use crate::services::Services;

/// Captures a text. `progress` receives each step of the run as it starts
/// and ends, so the dialog can show the run as it happens.
#[tauri::command]
pub async fn capture_submit(
    state: State<'_, Services>,
    input: CaptureInput,
    progress: Channel<StepReport>,
) -> AppResult<CaptureOutcome> {
    run(state, move |s| pipeline::capture_reporting(s, input, &|step| report(&progress, step))).await
}

#[tauri::command]
pub async fn integration_retry(
    state: State<'_, Services>,
    run_id: String,
    progress: Channel<StepReport>,
) -> AppResult<RunView> {
    run(state, move |s| pipeline::retry_reporting(s, &run_id, &|step| report(&progress, step))).await
}

/// A closed dialog no longer listens; the run goes on and is recorded anyway.
fn report(progress: &Channel<StepReport>, step: &StepReport) {
    let _ = progress.send(step.clone());
}

#[tauri::command]
pub async fn integration_undo(state: State<'_, Services>, run_id: String) -> AppResult<RunView> {
    run(state, move |s| pipeline::undo(s, &run_id)).await
}

#[tauri::command]
pub async fn integration_latest(state: State<'_, Services>) -> AppResult<Option<RunView>> {
    run(state, pipeline::latest_undoable).await
}

/// Testing only: erases every capture and all knowledge. Settings stay.
#[tauri::command]
pub async fn data_erase(state: State<'_, Services>) -> AppResult<()> {
    run(state, pipeline::erase_everything).await
}

/// Integrates the synthetic sample captures through the real pipeline.
#[tauri::command]
pub async fn samples_load(state: State<'_, Services>) -> AppResult<Vec<CaptureOutcome>> {
    run(state, fixtures::load_samples).await
}
