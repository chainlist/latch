//! Typed links between canonical cards.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection};

use crate::domain::RelationKind;
use crate::error::AppResult;
use crate::util::new_id;

/// Inserts unless the same relation exists; `None` when it did.
pub fn insert(
    conn: &Connection,
    from: &str,
    to: &str,
    kind: RelationKind,
    inferred: bool,
    rationale: Option<&str>,
) -> AppResult<Option<String>> {
    let id = new_id();
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO relations (id, from_card_id, to_card_id, kind, inferred, rationale)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, from, to, kind, inferred, rationale],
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
