//! Typed links between canonical cards.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection};

use super::evidence::NewEvidence;
use crate::domain::RelationKind;
use crate::error::AppResult;
use crate::util::new_id;

/// A typed link as a proposal states it, for cards or for subjects.
pub struct NewLink<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub kind: RelationKind,
    pub inferred: bool,
    pub rationale: &'a str,
    /// The excerpts that state the link, if the source states it.
    pub evidence: &'a [NewEvidence],
}

/// Inserts a card relation unless the same one exists; `None` when it did.
pub fn insert(conn: &Connection, link: &NewLink<'_>) -> AppResult<Option<String>> {
    insert_into(conn, "relations (id, from_card_id, to_card_id", link)
}

/// Inserts a subject relation unless the same one exists; `None` when it did.
pub fn insert_subject_relation(conn: &Connection, link: &NewLink<'_>) -> AppResult<Option<String>> {
    insert_into(conn, "subject_relations (id, from_subject_id, to_subject_id", link)
}

fn insert_into(conn: &Connection, table_and_ends: &str, link: &NewLink<'_>) -> AppResult<Option<String>> {
    let id = new_id();
    let inserted = conn.execute(
        &format!(
            "INSERT OR IGNORE INTO {table_and_ends}, kind, inferred, rationale, evidence_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        ),
        params![
            id,
            link.from,
            link.to,
            link.kind,
            link.inferred,
            link.rationale,
            serde_json::to_string(link.evidence)?
        ],
    )?;
    Ok((inserted == 1).then_some(id))
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM relations WHERE id = ?1", params![id])?;
    Ok(())
}

/// True when `from supersedes to` would close a cycle of supersession.
pub fn supersession_cycle(conn: &Connection, from: &str, to: &str) -> AppResult<bool> {
    let mut edges: HashMap<String, Vec<String>> = HashMap::new();
    let mut statement = conn.prepare("SELECT from_card_id, to_card_id FROM relations WHERE kind = ?1")?;
    for row in statement.query_map(params![RelationKind::Supersedes], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (a, b): (String, String) = row?;
        edges.entry(a).or_default().push(b);
    }
    // A cycle exists when `from` is already reachable from `to`.
    let mut stack = vec![to.to_string()];
    let mut seen = HashSet::new();
    while let Some(node) = stack.pop() {
        if node == from {
            return Ok(true);
        }
        if seen.insert(node.clone()) {
            stack.extend(edges.get(&node).into_iter().flatten().cloned());
        }
    }
    Ok(false)
}
