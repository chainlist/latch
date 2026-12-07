//! A provider that answers with prepared answers, for the sample map and for
//! tests. It plays the model's part honestly: it only knows existing entities
//! through the step's input (`existing_knowledge` for the integration step,
//! `affected` for the visuals step), exactly like a real provider.
//!
//! Prepared answers reference the source and existing entities with
//! placeholders resolved against that input:
//! `{{source}}` (the source id), `{{subject:Title}}`,
//! `{{zone:Subject title/Zone title}}`, `{{card:Card title}}`,
//! `{{rev:Card title}}` (its current revision), `{{visual:Visual title}}`
//! and `{{vrev:Visual title}}`. Revisions are numbers: written as a JSON
//! string (`"{{rev:Card title}}"`) so that the file stays valid JSON, they
//! expand without their quotes.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::{Attempt, Provider, StepRequest};
use crate::domain::{PipelineStep, SCHEMA_VERSION};
use crate::error::{AppError, AppResult};
use crate::util::{content_hash, normalize_key};

/// What the model would answer at each step for one source.
#[derive(Debug, Clone, Copy)]
pub struct Prepared {
    pub extraction: &'static str,
    pub integration: &'static str,
    /// `None` answers with no visuals.
    pub visuals: Option<&'static str>,
}

pub struct FixtureProvider {
    /// Content hash of a source text to the answers prepared for it.
    answers: HashMap<String, Prepared>,
}

impl FixtureProvider {
    pub fn new(entries: impl IntoIterator<Item = (&'static str, Prepared)>) -> Self {
        FixtureProvider { answers: entries.into_iter().map(|(text, answers)| (content_hash(text), answers)).collect() }
    }
}

impl Provider for FixtureProvider {
    fn answer(&self, request: &StepRequest<'_>) -> Attempt {
        let Some(prepared) = self.answers.get(&content_hash(request.source_text)) else {
            return Attempt::unmetered(Err(AppError::Provider("No prepared answer for this source".into())));
        };
        let template = match request.step {
            PipelineStep::Extraction => Some(prepared.extraction),
            PipelineStep::Integration => Some(prepared.integration),
            PipelineStep::Visuals => prepared.visuals,
        };
        Attempt::unmetered(match template {
            Some(template) => expand(template, &request.input),
            None => Ok(json!({
                "schema_version": SCHEMA_VERSION,
                "source_id": request.input["source"]["id"],
                "visuals": [],
                "warnings": [],
            })
            .to_string()),
        })
    }
}

fn expand(template: &str, input: &Value) -> AppResult<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let close = after.find("}}").ok_or_else(|| AppError::Provider("Unclosed placeholder".into()))?;
        let placeholder = &after[..close];
        rest = &after[close + 2..];
        let number = placeholder.starts_with("rev:") || placeholder.starts_with("vrev:");
        if number && out.ends_with('"') && rest.starts_with('"') {
            out.pop();
            rest = &rest[1..];
        }
        out.push_str(&lookup(placeholder, input)?);
    }
    out.push_str(rest);
    Ok(out)
}

/// The items of a list in the step's knowledge, or none.
fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn lookup(placeholder: &str, input: &Value) -> AppResult<String> {
    if placeholder == "source" {
        return Ok(text(&input["source"], "id").to_string());
    }
    let knowledge = input.get("existing_knowledge").or_else(|| input.get("affected")).unwrap_or(&Value::Null);
    let (kind, key) = placeholder
        .split_once(':')
        .ok_or_else(|| AppError::Provider(format!("Malformed placeholder '{placeholder}'")))?;
    let same = |a: &str, b: &str| normalize_key(a) == normalize_key(b);
    let missing = || AppError::Provider(format!("'{placeholder}' is not in the existing knowledge"));
    let single = |found: Vec<(String, i64)>| match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(missing()),
        _ => Err(AppError::Provider(format!("'{placeholder}' is ambiguous"))),
    };
    let entry = |item: &Value| (text(item, "id").to_string(), item["revision"].as_i64().unwrap_or_default());
    let subject_id =
        |title: &str| list(knowledge, "subjects").find(|s| same(text(s, "title"), title)).map(|s| text(s, "id"));
    // A card is `{ content: { title } }` in existing knowledge and `{ title }`
    // among the affected cards.
    let card = |title: &str| {
        single(
            list(knowledge, "cards")
                .filter(|c| same(c["content"]["title"].as_str().unwrap_or_else(|| text(c, "title")), title))
                .map(entry)
                .collect(),
        )
    };
    let visual = |title: &str| {
        single(list(knowledge, "visuals").filter(|v| same(text(&v["visual"], "title"), title)).map(entry).collect())
    };
    match kind {
        "subject" => subject_id(key).map(str::to_string).ok_or_else(missing),
        "zone" => {
            let (subject, zone) = key.split_once('/').ok_or_else(missing)?;
            let subject_id = subject_id(subject).ok_or_else(missing)?;
            // The affected map also names each subject's other zones.
            let named = list(knowledge, "subjects")
                .filter(|s| text(s, "id") == subject_id)
                .flat_map(|s| list(s, "zones"))
                .map(|z| (subject_id, z));
            list(knowledge, "zones")
                .map(|z| (text(z, "subject_id"), z))
                .chain(named)
                .find(|(owner, z)| *owner == subject_id && same(text(z, "title"), zone))
                .map(|(_, z)| text(z, "id").to_string())
                .ok_or_else(missing)
        }
        "card" => card(key).map(|(id, _)| id),
        "rev" => card(key).map(|(_, revision)| revision.to_string()),
        "visual" => visual(key).map(|(id, _)| id),
        "vrev" => visual(key).map(|(_, revision)| revision.to_string()),
        _ => Err(missing()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(step: PipelineStep, input: Value) -> StepRequest<'static> {
        StepRequest { step, source_text: "Some text.", input }
    }

    #[test]
    fn resolves_placeholders_against_the_step_input() {
        let provider = FixtureProvider::new([(
            "Some text.",
            Prepared {
                extraction: r#"{"source_id":"{{source}}"}"#,
                integration: r#"{"card":"{{card:Links}}","revision":"{{rev:Links}}","zone":"{{zone:Design/Colors}}"}"#,
                visuals: Some(
                    r#"{"visual":"{{visual:Overview}}","revision":"{{vrev:Overview}}","zone":"{{zone:Design/Type}}"}"#,
                ),
            },
        )]);
        let source = json!({ "id": "src-1" });
        let extraction = provider.answer(&request(PipelineStep::Extraction, json!({ "source": source }))).answer;
        assert_eq!(extraction.unwrap(), r#"{"source_id":"src-1"}"#);

        let existing = json!({
            "subjects": [{ "id": "s1", "title": "Design" }],
            "zones": [{ "id": "z1", "subject_id": "s1", "title": "Colors" }],
            "cards": [{ "id": "c1", "revision": 3, "content": { "title": "Links" } }],
        });
        let integration = provider
            .answer(&request(PipelineStep::Integration, json!({ "source": source, "existing_knowledge": existing })));
        assert_eq!(integration.answer.unwrap(), r#"{"card":"c1","revision":3,"zone":"z1"}"#);

        let affected = json!({
            "subjects": [{ "id": "s1", "title": "Design", "zones": [{ "id": "z2", "title": "Type" }] }],
            "zones": [],
            "visuals": [{ "id": "v1", "revision": 2, "visual": { "title": "Overview" } }],
        });
        let visuals =
            provider.answer(&request(PipelineStep::Visuals, json!({ "source": source, "affected": affected })));
        assert_eq!(visuals.answer.unwrap(), r#"{"visual":"v1","revision":2,"zone":"z2"}"#);
    }

    #[test]
    fn answers_no_visuals_when_none_are_prepared() {
        let provider =
            FixtureProvider::new([("Some text.", Prepared { extraction: "{}", integration: "{}", visuals: None })]);
        let attempt = provider.answer(&request(PipelineStep::Visuals, json!({ "source": { "id": "src-1" } })));
        let answer: Value = serde_json::from_str(&attempt.answer.unwrap()).unwrap();
        assert_eq!(
            answer,
            json!({ "schema_version": SCHEMA_VERSION, "source_id": "src-1", "visuals": [], "warnings": [] })
        );
        let unknown = request(PipelineStep::Extraction, json!({}));
        let other = StepRequest { source_text: "Other text.", ..unknown };
        assert!(provider.answer(&other).answer.is_err());
    }
}
