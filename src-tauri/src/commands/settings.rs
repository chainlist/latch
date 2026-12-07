//! The extraction provider chosen in Settings.

use tauri::State;

use super::run;
use crate::error::AppResult;
use crate::provider::settings::{self, ProviderInput, ProviderView};
use crate::services::Services;

#[tauri::command]
pub async fn provider_get(state: State<'_, Services>) -> AppResult<ProviderView> {
    run(state, settings::view).await
}

#[tauri::command]
pub async fn provider_save(state: State<'_, Services>, input: ProviderInput) -> AppResult<ProviderView> {
    run(state, move |s| settings::save(s, input)).await
}

#[tauri::command]
pub async fn provider_forget_key(state: State<'_, Services>) -> AppResult<ProviderView> {
    run(state, settings::forget_key).await
}

/// Asks the provider whether the saved key and model work. Sends no knowledge.
#[tauri::command]
pub async fn provider_check(state: State<'_, Services>) -> AppResult<()> {
    run(state, settings::check).await
}
