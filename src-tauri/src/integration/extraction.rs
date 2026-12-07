//! Checks the extraction step's answer before anything else is paid for:
//! every excerpt must quote the current source (it is resolved to byte
//! offsets here), every unit must cite excerpts it declares. A quote the
//! source does not contain fails the run here, not after the integration
//! call has been billed.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::integrate::SourceRef;
use super::proposal::{EvidenceInput, ExtractionAnswer};
use super::quote;
use crate::domain::check;
use crate::domain::limits::{COVERAGE_MAX, EVIDENCE_MAX, LABEL_MAX, TARGETS_MAX, TEXT_MAX};
use crate::error::{invalid, AppError, AppResult};
use crate::repo::evidence::NewEvidence;

/// A checked extraction: excerpts resolved against the source, by id.
#[derive(Debug, Clone, Default)]
pub struct Extracted {
    pub excerpts: HashMap<String, NewEvidence>,
    /// In the order the model listed them.
    pub units: Vec<Unit>,
    /// Excerpt ids in the order the model listed them.
    order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub id: String,
    pub description: String,
    pub evidence_ids: Vec<String>,
}

impl Extracted {
    pub fn is_unit(&self, id: &str) -> bool {
        self.units.iter().any(|unit| unit.id == id)
    }

    pub fn unit(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    /// The source's own words for a unit: its first excerpt.
    pub fn quote_of(&self, unit: &Unit) -> String {
        unit.evidence_ids.first().and_then(|id| self.excerpts.get(id)).map(|e| e.excerpt.clone()).unwrap_or_default()
    }

    /// What the integration step is told: the units, and each excerpt as
    /// the source has it.
    pub fn for_integration(&self) -> ExtractionInput<'_> {
        ExtractionInput {
            units: self
                .units
                .iter()
                .map(|u| UnitView { id: &u.id, description: &u.description, evidence_ids: &u.evidence_ids })
                .collect(),
            evidence: self
                .order
                .iter()
                .filter_map(|id| self.excerpts.get(id).map(|e| (id, e)))
                .map(|(id, e)| EvidenceView {
                    id,
                    quote: &e.excerpt,
                    timestamp: e.timestamp_label.as_deref(),
                    url: e.locator_url.as_deref(),
                })
                .collect(),
        }
    }
}

/// The `extraction` the integration step receives.
#[derive(Debug, Serialize)]
pub struct ExtractionInput<'a> {
    pub units: Vec<UnitView<'a>>,
    pub evidence: Vec<EvidenceView<'a>>,
}

#[derive(Debug, Serialize)]
pub struct UnitView<'a> {
    pub id: &'a str,
    pub description: &'a str,
    pub evidence_ids: &'a [String],
}

#[derive(Debug, Serialize)]
pub struct EvidenceView<'a> {
    pub id: &'a str,
    pub quote: &'a str,
    pub timestamp: Option<&'a str>,
    pub url: Option<&'a str>,
}

pub fn resolve(source: SourceRef<'_>, answer: &ExtractionAnswer) -> AppResult<Extracted> {
    if answer.source_id != source.id {
        return Err(invalid(format!(
            "The extraction is for source '{}', not the one being integrated",
            answer.source_id
        )));
    }
    check::max_items("evidence", &answer.evidence, EVIDENCE_MAX)?;
    check::max_items("units", &answer.units, COVERAGE_MAX)?;
    let mut extracted = Extracted::default();
    for input in &answer.evidence {
        let place = || format!("Evidence '{}'", input.id);
        check::id("Evidence id", &input.id).map_err(|e| locate(place(), e))?;
        if extracted.excerpts.contains_key(&input.id) {
            return Err(locate(place(), invalid("the id is used twice")));
        }
        let excerpt = excerpt(source, input).map_err(|e| locate(place(), e))?;
        extracted.excerpts.insert(input.id.clone(), excerpt);
        extracted.order.push(input.id.clone());
    }
    let mut seen = HashSet::new();
    for input in &answer.units {
        let place = || format!("Unit '{}'", input.id);
        check::id("Unit id", &input.id).map_err(|e| locate(place(), e))?;
        if !seen.insert(input.id.as_str()) || extracted.excerpts.contains_key(&input.id) {
            return Err(locate(place(), invalid("the id is used twice")));
        }
        check::text("description", &input.description, TEXT_MAX).map_err(|e| locate(place(), e))?;
        check::some_items("evidence_ids", &input.evidence_ids, TARGETS_MAX).map_err(|e| locate(place(), e))?;
        if let Some(unknown) = input.evidence_ids.iter().find(|id| !extracted.excerpts.contains_key(*id)) {
            return Err(locate(place(), invalid(format!("Unknown evidence '{unknown}'"))));
        }
        extracted.units.push(Unit {
            id: input.id.clone(),
            description: input.description.clone(),
            evidence_ids: input.evidence_ids.clone(),
        });
    }
    Ok(extracted)
}

/// Resolves an excerpt to its place in the current source.
fn excerpt(source: SourceRef<'_>, input: &EvidenceInput) -> AppResult<NewEvidence> {
    check::optional_text("timestamp", input.timestamp.as_deref(), LABEL_MAX)?;
    check::optional_url("url", input.url.as_deref())?;
    let span = quote::resolve(source.text, &input.quote)?;
    Ok(NewEvidence {
        source_id: source.id.to_string(),
        start: span.start as i64,
        end: span.end as i64,
        excerpt: source.text[span.start..span.end].to_string(),
        locator_url: input.url.clone(),
        timestamp_label: input.timestamp.clone(),
    })
}

/// Says which part of an answer an error is about.
pub fn locate(place: String, error: AppError) -> AppError {
    match error {
        AppError::Validation(message) => AppError::Validation(format!("{place}: {message}")),
        AppError::Conflict(message) => AppError::Conflict(format!("{place}: {message}")),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integration::proposal::UnitInput;

    const TEXT: &str = "Review, Nov 30. The domain list will be kept inside the RTB core for the first step.";

    fn answer(quote: &str, cited: &str) -> ExtractionAnswer {
        ExtractionAnswer {
            schema_version: "3.0".into(),
            source_id: "src".into(),
            evidence: vec![EvidenceInput { id: "ev_1".into(), quote: quote.into(), timestamp: None, url: None }],
            units: vec![UnitInput {
                id: "k_1".into(),
                description: "Where the domain list lives".into(),
                evidence_ids: vec![cited.into()],
            }],
        }
    }

    fn source() -> SourceRef<'static> {
        SourceRef { id: "src", text: TEXT }
    }

    #[test]
    fn excerpts_are_resolved_and_shown_as_the_source_has_them() {
        let extracted =
            resolve(source(), &answer("The domain list  will be kept inside\nthe RTB core", "ev_1")).unwrap();
        let unit = extracted.unit("k_1").unwrap();
        assert_eq!(extracted.quote_of(unit), "The domain list will be kept inside the RTB core");
        let input = serde_json::to_value(extracted.for_integration()).unwrap();
        assert_eq!(input["evidence"][0]["quote"], "The domain list will be kept inside the RTB core");
        assert_eq!(input["units"][0]["evidence_ids"][0], "ev_1");
    }

    #[test]
    fn invented_quotes_and_unknown_citations_are_rejected() {
        let invented = resolve(source(), &answer("The domain list moves to the Deal Service", "ev_1")).unwrap_err();
        assert!(invented.to_string().starts_with("Evidence 'ev_1'"), "{invented}");
        let unknown = resolve(source(), &answer("The domain list will be kept", "ev_9")).unwrap_err();
        assert!(unknown.to_string().contains("Unknown evidence 'ev_9'"), "{unknown}");
        let mut other = answer("The domain list will be kept", "ev_1");
        other.source_id = "elsewhere".into();
        assert!(resolve(source(), &other).is_err());
    }
}
