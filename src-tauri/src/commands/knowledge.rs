//! Reads for the four zoom levels, search and source inspection. All work
//! offline: they only touch the local database.

use tauri::State;

use super::run;
use crate::error::AppResult;
use crate::query::card::{CardDetail, VersionView};
use crate::query::map::MapView;
use crate::query::search::SearchHit;
use crate::query::source::SourceView;
use crate::query::subject::SubjectView;
use crate::query::zone::ZoneView;
use crate::query::{card, map, search, source, subject, zone};
use crate::services::Services;

#[tauri::command]
pub async fn map_get(state: State<'_, Services>) -> AppResult<MapView> {
    run(state, |s| s.db.read(map::get)).await
}

#[tauri::command]
pub async fn subject_get(state: State<'_, Services>, id: String) -> AppResult<SubjectView> {
    run(state, move |s| s.db.read(|c| subject::get(c, &id))).await
}

#[tauri::command]
pub async fn zone_get(state: State<'_, Services>, id: String) -> AppResult<ZoneView> {
    run(state, move |s| s.db.read(|c| zone::get(c, &id))).await
}

#[tauri::command]
pub async fn card_get(state: State<'_, Services>, id: String) -> AppResult<CardDetail> {
    run(state, move |s| s.db.read(|c| card::get(c, &id))).await
}

#[tauri::command]
pub async fn card_history(state: State<'_, Services>, id: String) -> AppResult<Vec<VersionView>> {
    run(state, move |s| s.db.read(|c| card::history(c, &id))).await
}

#[tauri::command]
pub async fn source_get(state: State<'_, Services>, id: String, evidence_id: Option<String>) -> AppResult<SourceView> {
    run(state, move |s| s.db.read(|c| source::get(c, &id, evidence_id.as_deref()))).await
}

#[tauri::command]
pub async fn search(state: State<'_, Services>, query: String) -> AppResult<Vec<SearchHit>> {
    run(state, move |s| s.db.read(|c| search::run(c, &query))).await
}
