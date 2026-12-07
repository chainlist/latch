//! Resolves a quoted excerpt to UTF-8 byte offsets in the source text.
//!
//! Exact matches win. Otherwise the match tolerates what models commonly
//! change without changing meaning: runs of white space, typographic quotes
//! and dashes. The stored excerpt is always the source's own text.

use crate::domain::limits::{QUOTE_MAX, QUOTE_MIN};
use crate::error::{invalid, AppResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

pub fn resolve(text: &str, quote: &str) -> AppResult<Span> {
    let quote = quote.trim();
    let length = quote.chars().count();
    if !(QUOTE_MIN..=QUOTE_MAX).contains(&length) {
        return Err(invalid(format!("Evidence quotes must be {QUOTE_MIN} to {QUOTE_MAX} characters")));
    }
    let exact: Vec<usize> = text.match_indices(quote).map(|(i, _)| i).take(2).collect();
    match exact.as_slice() {
        [start] => return Ok(Span { start: *start, end: start + quote.len() }),
        [_, _, ..] => return Err(ambiguous(quote)),
        [] => {}
    }
    let source = Folded::new(text);
    let needle = Folded::new(quote).text;
    let found: Vec<usize> = source.text.match_indices(needle.as_str()).map(|(i, _)| i).take(2).collect();
    match found.as_slice() {
        [start] => Ok(source.original_span(*start, start + needle.len())),
        [_, _, ..] => Err(ambiguous(quote)),
        [] => Err(invalid(format!("Evidence quote not found in the source: \"{}\"", preview(quote)))),
    }
}

fn ambiguous(quote: &str) -> crate::error::AppError {
    invalid(format!("Evidence quote appears more than once in the source: \"{}\"", preview(quote)))
}

fn preview(quote: &str) -> String {
    quote.chars().take(80).collect()
}

/// Text folded for matching, with a map back to the original bytes.
struct Folded {
    text: String,
    /// For each byte of `text` that starts a char: the original byte range.
    origin: Vec<(usize, usize)>,
}

impl Folded {
    fn new(original: &str) -> Folded {
        let mut text = String::with_capacity(original.len());
        let mut origin: Vec<(usize, usize)> = Vec::with_capacity(original.len());
        let mut in_space = false;
        for (index, c) in original.char_indices() {
            let end = index + c.len_utf8();
            if c.is_whitespace() {
                if in_space {
                    // Extend the single space that stands for this run.
                    if let Some(last) = origin.last_mut() {
                        last.1 = end;
                    }
                    continue;
                }
                in_space = true;
                Self::push(&mut text, &mut origin, ' ', (index, end));
                continue;
            }
            in_space = false;
            Self::push(&mut text, &mut origin, fold(c), (index, end));
        }
        // Leading or trailing space carries no meaning in a quote.
        Folded { text, origin }.trimmed()
    }

    fn push(text: &mut String, origin: &mut Vec<(usize, usize)>, c: char, range: (usize, usize)) {
        for _ in 0..c.len_utf8() {
            origin.push(range);
        }
        text.push(c);
    }

    fn trimmed(mut self) -> Folded {
        let start = self.text.len() - self.text.trim_start().len();
        let end = self.text.trim_end().len();
        self.text = self.text[start..end].to_string();
        self.origin = self.origin[start..end].to_vec();
        self
    }

    fn original_span(&self, start: usize, end: usize) -> Span {
        Span { start: self.origin[start].0, end: self.origin[end - 1].1 }
    }
}

fn fold(c: char) -> char {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{201B}' | '\u{2032}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{201F}' | '\u{2033}' => '"',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{00A0}' => ' ',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "Intro.\nThe domain list will be kept   inside the RTB core.\n\u{201C}Blue\u{201D} links are favoured.";

    #[test]
    fn exact_match() {
        let span = resolve(TEXT, "The domain list will be kept").unwrap();
        assert_eq!(&TEXT[span.start..span.end], "The domain list will be kept");
    }

    #[test]
    fn tolerates_white_space_and_typography() {
        let span = resolve(TEXT, "kept inside the RTB core.").unwrap();
        assert_eq!(&TEXT[span.start..span.end], "kept   inside the RTB core.");
        let span = resolve(TEXT, "\"Blue\" links are favoured").unwrap();
        assert_eq!(&TEXT[span.start..span.end], "\u{201C}Blue\u{201D} links are favoured");
    }

    #[test]
    fn rejects_missing_ambiguous_and_tiny_quotes() {
        assert!(resolve(TEXT, "the domain list was extracted").is_err());
        assert!(resolve("same words. same words.", "same words").is_err());
        assert!(resolve(TEXT, "RTB").is_err());
    }
}
