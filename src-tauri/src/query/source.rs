//! The original capture, read only when the user asks to see it. When opened
//! from an excerpt, the text comes split around it so the UI can highlight
//! it without converting UTF-8 offsets.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::repo::found;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    pub id: String,
    pub title: Option<String>,
    pub captured_at: String,
    pub event_date: Option<String>,
    pub source_url: Option<String>,
    pub before: String,
    pub highlight: String,
    pub after: String,
}

pub fn get(conn: &Connection, id: &str, evidence_id: Option<&str>) -> AppResult<SourceView> {
    let row = conn
        .query_row(
            "SELECT title, captured_at, event_date, source_url, raw_text FROM sources WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    let (title, captured_at, event_date, source_url, mut text) = found(row, || format!("source {id}"))?;
    let (start, end) = match evidence_id {
        Some(evidence_id) => {
            let span: Option<(i64, i64)> = conn
                .query_row(
                    "SELECT start_offset, end_offset FROM evidence WHERE id = ?1 AND source_id = ?2",
                    params![evidence_id, id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let (start, end) = found(span, || format!("evidence {evidence_id}"))?;
            (start as usize, end as usize)
        }
        None => (text.len(), text.len()),
    };
    if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return Err(AppError::Internal(format!("Evidence offsets do not fit source {id}")));
    }
    let after = text.split_off(end);
    let highlight = text.split_off(start);
    Ok(SourceView { id: id.to_string(), title, captured_at, event_date, source_url, before: text, highlight, after })
}
