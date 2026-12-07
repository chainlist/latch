//! Field checks shared by every validator. Each returns a validation error
//! naming the field, so a rejected proposal says what was wrong.

use crate::error::{invalid, AppResult};
use crate::util::{is_iso_date, is_safe_url};

use super::limits::{ID_MAX, URL_MAX};

/// Required single-line or multi-line text: not blank, at most `max` chars,
/// no control characters other than newlines and tabs.
pub fn text(field: &str, value: &str, max: usize) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(invalid(format!("{field} must not be empty")));
    }
    bounded(field, value, max)
}

pub fn optional_text(field: &str, value: Option<&str>, max: usize) -> AppResult<()> {
    match value {
        Some(v) => text(field, v, max),
        None => Ok(()),
    }
}

fn bounded(field: &str, value: &str, max: usize) -> AppResult<()> {
    if value.chars().count() > max {
        return Err(invalid(format!("{field} is longer than {max} characters")));
    }
    if value.chars().any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r') {
        return Err(invalid(format!("{field} contains control characters")));
    }
    Ok(())
}

pub fn optional_date(field: &str, value: Option<&str>) -> AppResult<()> {
    match value {
        Some(v) if !is_iso_date(v) => Err(invalid(format!("{field} must be a YYYY-MM-DD date"))),
        _ => Ok(()),
    }
}

pub fn optional_url(field: &str, value: Option<&str>) -> AppResult<()> {
    match value {
        Some(v) if v.len() > URL_MAX || !is_safe_url(v) => {
            Err(invalid(format!("{field} must be an http or https link")))
        }
        _ => Ok(()),
    }
}

pub fn max_items<T>(field: &str, items: &[T], max: usize) -> AppResult<()> {
    if items.len() > max {
        return Err(invalid(format!("{field} has more than {max} items")));
    }
    Ok(())
}

/// A list that must hold between 1 and `max` items.
pub fn some_items<T>(field: &str, items: &[T], max: usize) -> AppResult<()> {
    if items.is_empty() {
        return Err(invalid(format!("{field} must not be empty")));
    }
    max_items(field, items, max)
}

/// An identifier chosen by the model (a temporary id, a visual node id):
/// 1 to `ID_MAX` characters, no spaces or control characters.
pub fn id(field: &str, value: &str) -> AppResult<()> {
    let ok = !value.is_empty()
        && value.chars().count() <= ID_MAX
        && !value.chars().any(|c| c.is_whitespace() || c.is_control());
    if !ok {
        return Err(invalid(format!("{field} '{value}' must be 1 to {ID_MAX} characters without spaces")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_rules() {
        assert!(text("title", "  ", 10).is_err());
        assert!(text("title", "abcdefghijk", 10).is_err());
        assert!(text("title", "ok\nline", 10).is_ok());
        assert!(text("title", "bell\u{7}", 10).is_err());
    }
}
