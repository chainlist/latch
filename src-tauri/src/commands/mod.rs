//! Tauri commands: the only surface the webview can call. Each command is a
//! thin, typed wrapper; the work runs on a blocking thread (never the
//! window's thread, never an async worker) through [`run`].
//!
//! Adding a command: write it in the module of its area, register it in
//! `lib.rs`, and add its typed wrapper to `src/lib/api/commands.ts`.

pub mod capture;
pub mod knowledge;
pub mod navigation;
pub mod settings;

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::services::Services;

pub(crate) async fn run<T, F>(state: State<'_, Services>, work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Services) -> AppResult<T> + Send + 'static,
{
    let services = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&services))
        .await
        .map_err(|e| AppError::Internal(format!("Background task failed: {e}")))?
}
