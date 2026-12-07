//! Small helpers shared by every layer: identifiers, timestamps, hashing.

use std::fmt::Write;

use chrono::{SecondsFormat, Utc};
use sha2::{Digest, Sha256};

/// Durable identifiers are application-generated UUIDs, never titles or
/// model-generated values.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// RFC 3339 UTC timestamp with millisecond precision. Sorts lexicographically.
pub fn now_utc() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Identity hash of a capture. Line endings and surrounding blank space do not
/// make two captures different; anything else does.
pub fn content_hash(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    let digest = Sha256::digest(normalized.trim().as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest.iter() {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Comparison key for titles: case, surrounding and repeated white space do
/// not make two titles different.
pub fn normalize_key(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// True for `YYYY-MM-DD`.
pub fn is_iso_date(value: &str) -> bool {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
}

/// Only plain web links are kept as openable metadata. They are never fetched.
pub fn is_safe_url(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && !value.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_hash_ignores_line_endings_and_outer_space() {
        assert_eq!(content_hash("a\r\nb\n"), content_hash("  a\nb"));
        assert_ne!(content_hash("a b"), content_hash("a  b"));
    }

    #[test]
    fn safe_url_accepts_only_web_links() {
        assert!(is_safe_url("https://example.com/a"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("file:///c:/x"));
        assert!(!is_safe_url("https://exa mple.com"));
    }
}
