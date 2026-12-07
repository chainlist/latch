//! Vestige backend. Layers, from the webview inwards:
//!
//! - `commands`: typed IPC surface, thin wrappers on blocking threads.
//! - `query`: read models, one per screen.
//! - `integration`: capture pipeline, proposal validation, atomic apply, undo.
//! - `provider`: extraction providers and their settings (none by default).
//! - `repo`: every data-changing SQL statement, per table family.
//! - `domain`: vocabulary, payload and visual types, limits and field checks.
//! - `db`: connection, migrations, transactions.
//! - `legacy`: the one-time upgrade of knowledge from the first contract.

pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod fixtures;
pub mod integration;
pub mod legacy;
pub mod provider;
pub mod query;
pub mod repo;
pub mod services;
pub mod util;

use tauri::Manager;

use crate::services::Services;

const DATABASE_FILE: &str = "vestige.db";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // %APPDATA%\com.vestige.desktop on Windows.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = db::Db::open(&dir.join(DATABASE_FILE))?;
            legacy::upgrade(&db)?;
            app.manage(Services::configured(db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::knowledge::map_get,
            commands::knowledge::subject_get,
            commands::knowledge::zone_get,
            commands::knowledge::card_get,
            commands::knowledge::card_history,
            commands::knowledge::source_get,
            commands::knowledge::search,
            commands::capture::capture_submit,
            commands::capture::integration_retry,
            commands::capture::integration_undo,
            commands::capture::integration_latest,
            commands::capture::samples_load,
            commands::capture::data_erase,
            commands::navigation::navigation_save,
            commands::navigation::navigation_restore,
            commands::settings::provider_get,
            commands::settings::provider_save,
            commands::settings::provider_forget_key,
            commands::settings::provider_check,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Vestige");
}
