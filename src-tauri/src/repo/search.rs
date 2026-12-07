//! The full-text index. It mirrors what the user can navigate to (subjects,
//! zones, current card versions) and is updated in the same transaction as
//! the data, so it never drifts.

use rusqlite::{params, Connection, OptionalExtension};

use super::cards;
use crate::domain::payload::CardPayload;
use crate::error::AppResult;

pub const SUBJECT: &str = "subject";
pub const ZONE: &str = "zone";
pub const CARD: &str = "card";

pub fn remove(conn: &Connection, kind: &str, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM search_index WHERE kind = ?1 AND ref_id = ?2", params![kind, id])?;
    Ok(())
}

fn put(conn: &Connection, kind: &str, id: &str, title: &str, body: &str) -> AppResult<()> {
    remove(conn, kind, id)?;
    conn.execute(
        "INSERT INTO search_index (kind, ref_id, title, body) VALUES (?1, ?2, ?3, ?4)",
        params![kind, id, title, body],
    )?;
    Ok(())
}

pub fn index_subject(conn: &Connection, id: &str) -> AppResult<()> {
    index_titled(conn, SUBJECT, id, "SELECT title, description FROM subjects WHERE id = ?1")
}

pub fn index_zone(conn: &Connection, id: &str) -> AppResult<()> {
    index_titled(conn, ZONE, id, "SELECT title, description FROM zones WHERE id = ?1")
}

fn index_titled(conn: &Connection, kind: &str, id: &str, sql: &str) -> AppResult<()> {
    let row: Option<(String, Option<String>)> =
        conn.query_row(sql, params![id], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
    match row {
        Some((title, description)) => put(conn, kind, id, &title, description.as_deref().unwrap_or("")),
        None => remove(conn, kind, id),
    }
}

/// Indexes the card's current version (or drops it when there is none).
pub fn index_card(conn: &Connection, id: &str) -> AppResult<()> {
    match cards::current(conn, id)? {
        Some(current) => {
            let body = card_body(&current.content.summary, &current.content.payload);
            put(conn, CARD, id, &current.content.title, &body)
        }
        None => remove(conn, CARD, id),
    }
}

/// Searchable text of a card: its summary plus the payload's prose fields.
fn card_body(summary: &str, payload: &CardPayload) -> String {
    let mut parts: Vec<&str> = vec![summary];
    let fields = [
        &payload.rationale,
        &payload.value,
        &payload.unit,
        &payload.scope,
        &payload.owner,
        &payload.impact,
        &payload.mitigation,
    ];
    parts.extend(fields.into_iter().flatten().map(String::as_str));
    parts.extend(payload.alternatives.iter().map(|a| a.label.as_str()));
    parts.join("\n")
}

/// Turns what the user typed into a safe FTS5 expression: every word becomes
/// a quoted prefix term, so partial words match and no FTS syntax leaks in.
/// `None` when nothing searchable remains.
pub fn match_expression(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(12)
        .map(|word| format!("\"{}\"*", word.to_lowercase()))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// Same, but any term may match: used to find merge candidates for a
/// capture, ranked by relevance.
pub fn any_of(words: &[String]) -> Option<String> {
    let terms: Vec<String> = words.iter().map(|word| format!("\"{}\"", word.replace('"', ""))).collect();
    (!terms.is_empty()).then(|| terms.join(" OR "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_expression_is_safe_and_prefixed() {
        assert_eq!(match_expression("Max score"), Some("\"max\"* \"score\"*".into()));
        assert_eq!(match_expression("a\" OR b NEAR(c)"), Some("\"a\"* \"or\"* \"b\"* \"near\"* \"c\"*".into()));
        assert_eq!(match_expression("  -- "), None);
    }
}
