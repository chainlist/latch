//! The last place the user looked at, restored on the next launch
//! (spec 3.2). Restoring validates it: whatever no longer exists is dropped,
//! falling back towards the global map.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::repo::{app_state, exists, structure};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location {
    #[serde(default)]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub zone_id: Option<String>,
    #[serde(default)]
    pub card_id: Option<String>,
}

pub fn save(conn: &Connection, location: &Location) -> AppResult<()> {
    app_state::set(conn, app_state::LAST_LOCATION, &serde_json::to_string(location)?)
}

pub fn restore(conn: &Connection) -> AppResult<Location> {
    let saved = app_state::get(conn, app_state::LAST_LOCATION)?
        .and_then(|json| serde_json::from_str::<Location>(&json).ok())
        .unwrap_or_default();
    let mut valid = Location::default();
    let Some(subject_id) = saved.subject_id.filter(|id| structure::subject_exists(conn, id).unwrap_or(false)) else {
        return Ok(valid);
    };
    valid.subject_id = Some(subject_id.clone());
    let Some(zone_id) = saved.zone_id else { return Ok(valid) };
    if structure::zone_subject(conn, &zone_id)?.as_deref() != Some(subject_id.as_str()) {
        return Ok(valid);
    }
    valid.zone_id = Some(zone_id.clone());
    if let Some(card_id) = saved.card_id {
        let shown =
            exists(conn, "SELECT 1 FROM memberships WHERE card_id = ?1 AND zone_id = ?2", params![card_id, zone_id])?;
        if shown {
            valid.card_id = Some(card_id);
        }
    }
    Ok(valid)
}
