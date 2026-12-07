//! Persisted navigation state.

use tauri::State;

use super::run;
use crate::error::AppResult;
use crate::query::navigation::{self, Location};
use crate::services::Services;

#[tauri::command]
pub async fn navigation_save(state: State<'_, Services>, location: Location) -> AppResult<()> {
    run(state, move |s| s.db.write(|tx| navigation::save(tx, &location))).await
}

#[tauri::command]
pub async fn navigation_restore(state: State<'_, Services>) -> AppResult<Location> {
    run(state, |s| s.db.read(navigation::restore)).await
}
