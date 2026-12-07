//! A provider that answers with prepared proposals, for the sample map and
//! for tests. It plays the model's part honestly: it only knows existing
//! entities through the candidate context, exactly like a real provider.
//!
//! Prepared proposals reference existing entities with placeholders that are
//! resolved against that context:
//! `{{subject:Title}}`, `{{zone:Subject title/Zone title}}`,
//! `{{card:Card title}}` and `{{rev:Card title}}` (its current revision).

use std::collections::HashMap;

use super::{ProposalRequest, Provider};
use crate::error::{AppError, AppResult};
use crate::integration::context::CandidateContext;
use crate::util::{content_hash, normalize_key};

pub struct FixtureProvider {
    /// Content hash of a source text to the proposal prepared for it.
    proposals: HashMap<String, &'static str>,
}

impl FixtureProvider {
    pub fn new(entries: impl IntoIterator<Item = (&'static str, &'static str)>) -> Self {
        FixtureProvider {
            proposals: entries.into_iter().map(|(text, proposal)| (content_hash(text), proposal)).collect(),
        }
    }
}

impl Provider for FixtureProvider {
    fn propose(&self, request: &ProposalRequest<'_>) -> AppResult<String> {
        let template = self
            .proposals
            .get(&content_hash(request.source_text))
            .ok_or_else(|| AppError::Provider("No prepared proposal for this source".into()))?;
        expand(template, request.context)
    }
}

fn expand(template: &str, context: &CandidateContext) -> AppResult<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let close = after.find("}}").ok_or_else(|| AppError::Provider("Unclosed placeholder".into()))?;
        out.push_str(&lookup(&after[..close], context)?);
        rest = &after[close + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn lookup(placeholder: &str, context: &CandidateContext) -> AppResult<String> {
    let (kind, key) = placeholder
        .split_once(':')
        .ok_or_else(|| AppError::Provider(format!("Malformed placeholder '{placeholder}'")))?;
    let same = |a: &str, b: &str| normalize_key(a) == normalize_key(b);
    let missing = || AppError::Provider(format!("'{placeholder}' is not in the candidate context"));
    let subject_id = |title: &str| context.subjects.iter().find(|s| same(&s.title, title)).map(|s| s.id.clone());
    let card = |title: &str| {
        let mut matches = context.cards.iter().filter(|c| same(&c.title, title));
        match (matches.next(), matches.next()) {
            (Some(card), None) => Ok(card),
            (Some(_), Some(_)) => Err(AppError::Provider(format!("'{placeholder}' is ambiguous"))),
            _ => Err(missing()),
        }
    };
    match kind {
        "subject" => subject_id(key).ok_or_else(missing),
        "zone" => {
            let (subject, zone) = key.split_once('/').ok_or_else(missing)?;
            let subject_id = subject_id(subject).ok_or_else(missing)?;
            context
                .zones
                .iter()
                .find(|z| z.subject_id == subject_id && same(&z.title, zone))
                .map(|z| z.id.clone())
                .ok_or_else(missing)
        }
        "card" => card(key).map(|c| c.id.clone()),
        "rev" => card(key).map(|c| c.revision.to_string()),
        _ => Err(missing()),
    }
}
