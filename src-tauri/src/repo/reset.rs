//! Erasing every capture and all knowledge, for testing (the button in
//! Settings). Settings stay, and the API key is never in the database.
//! Temporary: remove it with its button once testing is over.

use rusqlite::{params, Connection};

use super::app_state;
use crate::error::AppResult;

/// Every table holding captures or knowledge, each before the tables it
/// references (`cards` and `visuals` point at their current version through
/// deferred keys, checked at commit).
const TABLES: &[&str] = &[
    "search_index",
    "relations",
    "subject_relations",
    "memberships",
    "evidence",
    "visual_versions",
    "visuals",
    "card_versions",
    "cards",
    "zones",
    "subjects",
    "integration_runs",
    "sources",
];

/// Deletes every row of `TABLES`, and the last location (it pointed into
/// them). Run in one transaction.
pub fn erase_all(conn: &Connection) -> AppResult<()> {
    for table in TABLES {
        conn.execute(&format!("DELETE FROM {table}"), [])?;
    }
    conn.execute("DELETE FROM app_state WHERE key = ?1", params![app_state::LAST_LOCATION])?;
    Ok(())
}

/// Rewrites the files without the erased text: until then, deleted rows stay
/// readable in free pages, in the search index and in the write-ahead log.
/// Run outside a transaction.
pub fn purge(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "INSERT INTO search_index (search_index) VALUES ('rebuild');
         VACUUM;
         PRAGMA wal_checkpoint(TRUNCATE);",
    )?;
    Ok(())
}
