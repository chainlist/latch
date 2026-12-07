//! Text search, the secondary way in (spec 3.2). Every hit carries the
//! place it belongs to, so a click navigates straight there.

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::db::all;
use crate::domain::limits::SEARCH_RESULTS_MAX;
use crate::error::AppResult;
use crate::repo::search::match_expression;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    /// `subject`, `zone` or `card`.
    pub kind: String,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub subject_id: String,
    pub subject_title: String,
    pub color_key: String,
    pub zone_id: Option<String>,
    pub zone_title: Option<String>,
}

pub fn run(conn: &Connection, query: &str) -> AppResult<Vec<SearchHit>> {
    let Some(expression) = match_expression(query) else { return Ok(Vec::new()) };
    all(
        conn,
        "SELECT si.kind, si.ref_id, si.title, snippet(search_index, 3, '', '', '…', 12),
                COALESCE(cs.id, zs.id, s.id), COALESCE(cs.title, zs.title, s.title),
                COALESCE(cs.color_key, zs.color_key, s.color_key),
                COALESCE(cz.id, z.id), COALESCE(cz.title, z.title)
         FROM search_index si
         LEFT JOIN subjects s ON si.kind = 'subject' AND s.id = si.ref_id
         LEFT JOIN zones z ON si.kind = 'zone' AND z.id = si.ref_id
         LEFT JOIN subjects zs ON zs.id = z.subject_id
         LEFT JOIN memberships pm ON si.kind = 'card' AND pm.card_id = si.ref_id AND pm.is_primary = 1
         LEFT JOIN zones cz ON cz.id = pm.zone_id
         LEFT JOIN subjects cs ON cs.id = cz.subject_id
         WHERE search_index MATCH ?1 AND COALESCE(cs.id, zs.id, s.id) IS NOT NULL
         ORDER BY bm25(search_index, 0.0, 0.0, 5.0, 1.0)
         LIMIT ?2",
        params![expression, SEARCH_RESULTS_MAX],
        |row| {
            Ok(SearchHit {
                kind: row.get(0)?,
                id: row.get(1)?,
                title: row.get(2)?,
                snippet: row.get(3)?,
                subject_id: row.get(4)?,
                subject_title: row.get(5)?,
                color_key: row.get(6)?,
                zone_id: row.get(7)?,
                zone_title: row.get(8)?,
            })
        },
    )
}
