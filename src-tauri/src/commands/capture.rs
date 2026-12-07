//! Capture, retry, undo, and the sample map.

use tauri::State;

use super::run;
use crate::error::AppResult;
use crate::fixtures;
use crate::integration::pipeline::{self, CaptureInput, CaptureOutcome, RunView};
use crate::services::Services;

#[tauri::command]
pub async fn capture_submit(state: State<'_, Services>, input: CaptureInput) -> AppResult<CaptureOutcome> {
    run(state, move |s| pipeline::capture(s, input)).await
}

#[tauri::command]
pub async fn integration_retry(state: State<'_, Services>, run_id: String) -> AppResult<RunView> {
    run(state, move |s| pipeline::retry(s, &run_id)).await
}

#[tauri::command]
pub async fn integration_undo(state: State<'_, Services>, run_id: String) -> AppResult<RunView> {
    run(state, move |s| pipeline::undo(s, &run_id)).await
}

#[tauri::command]
pub async fn integration_latest(state: State<'_, Services>) -> AppResult<Option<RunView>> {
    run(state, pipeline::latest_undoable).await
}

/// Integrates the synthetic sample captures through the real pipeline.
#[tauri::command]
pub async fn samples_load(state: State<'_, Services>) -> AppResult<Vec<CaptureOutcome>> {
    run(state, fixtures::load_samples).await
}
