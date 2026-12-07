//! Type-specific card content (`card_versions.payload_json`) and the
//! declarative diagram schema (spec 4.4 and 5.7). The model never emits
//! markup: diagrams are data, rendered by the app's own components.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::limits::*;
use super::{check, ActionStatus, CardType, DiagramKind, Tone};
use crate::error::{invalid, AppResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardPayload {
    /// Why, when the source says so. Any card type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Fact: a value as stated ("215"), with an optional unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Decision: what the decision covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Action: responsible party only when stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_status: Option<ActionStatus>,
    /// Risk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impact: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mitigation: Option<String>,
    /// Reference: an inert link, opened only on user action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Question or decision: competing positions, each with its own evidence
    /// (`evidence.supports` holds the alternative's key).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<Alternative>,
    /// Mechanism: a structured diagram.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<Diagram>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Alternative {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CardPayload {
    /// Fills defaults that must never be guessed later (an action with no
    /// stated status is `unknown`) and drops an empty `none` diagram.
    pub fn normalized(mut self, card_type: CardType) -> Self {
        if card_type == CardType::Action && self.action_status.is_none() {
            self.action_status = Some(ActionStatus::Unknown);
        }
        if matches!(&self.diagram, Some(d) if d.kind == DiagramKind::None) {
            self.diagram = None;
        }
        self
    }

    pub fn validate(&self, card_type: CardType) -> AppResult<()> {
        use CardType::*;
        let owner = card_type.as_str();
        let t = card_type;
        check::optional_text("payload.rationale", self.rationale.as_deref(), TEXT_MAX)?;
        text_field(t == Fact, "payload.value", &self.value, LABEL_MAX, owner)?;
        text_field(t == Fact, "payload.unit", &self.unit, LABEL_MAX, owner)?;
        text_field(t == Decision, "payload.scope", &self.scope, TEXT_MAX, owner)?;
        text_field(t == Action, "payload.owner", &self.owner, LABEL_MAX, owner)?;
        text_field(t == Risk, "payload.impact", &self.impact, TEXT_MAX, owner)?;
        text_field(t == Risk, "payload.mitigation", &self.mitigation, TEXT_MAX, owner)?;
        if t == Action {
            check::optional_date("payload.dueDate", self.due_date.as_deref())?;
        } else {
            check::absent("payload.dueDate", &self.due_date, owner)?;
            check::absent("payload.actionStatus", &self.action_status, owner)?;
        }
        if t == Reference {
            check::optional_url("payload.url", self.url.as_deref())?;
        } else {
            check::absent("payload.url", &self.url, owner)?;
        }
        if !matches!(t, Question | Decision) && !self.alternatives.is_empty() {
            return Err(invalid(format!("payload.alternatives is not allowed on a {owner} card")));
        }
        self.validate_alternatives()?;
        match (&self.diagram, t) {
            (Some(diagram), Mechanism) => diagram.validate(),
            (Some(_), _) => Err(invalid(format!("payload.diagram is not allowed on a {owner} card"))),
            (None, _) => Ok(()),
        }
    }

    fn validate_alternatives(&self) -> AppResult<()> {
        check::max_items("payload.alternatives", &self.alternatives, ALTERNATIVES_MAX)?;
        let mut keys = HashSet::new();
        for alternative in &self.alternatives {
            check::text("alternative.key", &alternative.key, LABEL_MAX)?;
            check::text("alternative.label", &alternative.label, LABEL_MAX)?;
            check::optional_text("alternative.detail", alternative.detail.as_deref(), TEXT_MAX)?;
            if !keys.insert(alternative.key.as_str()) {
                return Err(invalid(format!("Duplicate alternative key '{}'", alternative.key)));
            }
        }
        Ok(())
    }

    pub fn has_alternative(&self, key: &str) -> bool {
        self.alternatives.iter().any(|a| a.key == key)
    }
}

fn text_field(allowed: bool, name: &str, value: &Option<String>, max: usize, owner: &str) -> AppResult<()> {
    if allowed {
        check::optional_text(name, value.as_deref(), max)
    } else {
        check::absent(name, value, owner)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Diagram {
    pub kind: DiagramKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<DiagramNode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<DiagramEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<DiagramRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metrics: Vec<DiagramMetric>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<DiagramEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramNode {
    pub id: String,
    pub label: String,
    /// A card this node stands for. A ref in a proposal, a durable id once stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    /// Conceptual or inferred element, shown as such.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inferred: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramEdge {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inferred: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramRow {
    pub label: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramMetric {
    pub label: String,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagramEvent {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Diagram {
    pub fn validate(&self) -> AppResult<()> {
        use DiagramKind::*;
        check::optional_text("diagram.title", self.title.as_deref(), LABEL_MAX)?;
        let kind = self.kind;
        let graph = matches!(kind, Flow | Hierarchy);
        self.unused("nodes", self.nodes.len(), graph)?;
        self.unused("edges", self.edges.len(), graph)?;
        self.unused("columns", self.columns.len(), kind == Comparison)?;
        self.unused("rows", self.rows.len(), kind == Comparison)?;
        self.unused("metrics", self.metrics.len(), kind == Metric)?;
        self.unused("events", self.events.len(), kind == Timeline)?;
        match kind {
            Flow | Hierarchy => self.validate_graph(),
            Comparison => self.validate_comparison(),
            Timeline => {
                required("diagram.events", self.events.len(), DIAGRAM_EVENTS_MAX)?;
                for event in &self.events {
                    check::text("diagram event label", &event.label, LABEL_MAX)?;
                    check::optional_text("diagram event date", event.date.as_deref(), LABEL_MAX)?;
                    check::optional_text("diagram event detail", event.detail.as_deref(), TEXT_MAX)?;
                }
                Ok(())
            }
            Metric => {
                required("diagram.metrics", self.metrics.len(), DIAGRAM_METRICS_MAX)?;
                for metric in &self.metrics {
                    check::text("diagram metric label", &metric.label, LABEL_MAX)?;
                    check::optional_text("diagram metric unit", metric.unit.as_deref(), LABEL_MAX)?;
                    let max_ok = metric.max.map_or(true, |m| m.is_finite() && m > 0.0);
                    if !metric.value.is_finite() || !max_ok {
                        return Err(invalid("Diagram metric values must be finite numbers"));
                    }
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn unused(&self, field: &str, len: usize, used: bool) -> AppResult<()> {
        if !used && len > 0 {
            return Err(invalid(format!("diagram.{field} is not used by a {} diagram", self.kind.as_str())));
        }
        Ok(())
    }

    fn validate_graph(&self) -> AppResult<()> {
        required("diagram.nodes", self.nodes.len(), DIAGRAM_NODES_MAX)?;
        check::max_items("diagram.edges", &self.edges, DIAGRAM_EDGES_MAX)?;
        let mut ids = HashSet::new();
        for node in &self.nodes {
            let id_ok = !node.id.is_empty()
                && node.id.len() <= 40
                && node.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !id_ok {
                return Err(invalid(format!("Diagram node id '{}' must be 1-40 letters, digits, - or _", node.id)));
            }
            if !ids.insert(node.id.as_str()) {
                return Err(invalid(format!("Duplicate diagram node id '{}'", node.id)));
            }
            check::text("diagram node label", &node.label, LABEL_MAX)?;
        }
        let mut pairs = HashSet::new();
        for edge in &self.edges {
            if !ids.contains(edge.from.as_str()) || !ids.contains(edge.to.as_str()) {
                return Err(invalid(format!("Diagram edge {} -> {} points to an unknown node", edge.from, edge.to)));
            }
            if edge.from == edge.to {
                return Err(invalid(format!("Diagram edge {} -> {} is a self-loop", edge.from, edge.to)));
            }
            if !pairs.insert((edge.from.as_str(), edge.to.as_str())) {
                return Err(invalid(format!("Duplicate diagram edge {} -> {}", edge.from, edge.to)));
            }
            check::optional_text("diagram edge label", edge.label.as_deref(), LABEL_MAX)?;
        }
        Ok(())
    }

    fn validate_comparison(&self) -> AppResult<()> {
        required("diagram.columns", self.columns.len(), DIAGRAM_COLUMNS_MAX)?;
        required("diagram.rows", self.rows.len(), DIAGRAM_ROWS_MAX)?;
        for column in &self.columns {
            check::text("diagram column", column, LABEL_MAX)?;
        }
        for row in &self.rows {
            check::text("diagram row label", &row.label, LABEL_MAX)?;
            if row.values.len() != self.columns.len() {
                return Err(invalid(format!("Diagram row '{}' must have one value per column", row.label)));
            }
            for value in &row.values {
                check::optional_text("diagram cell", Some(value.as_str()).filter(|v| !v.is_empty()), LABEL_MAX)?;
            }
        }
        Ok(())
    }

    /// Rewrites every node's card ref (proposal ref to durable id).
    pub fn map_card_refs(&mut self, mut f: impl FnMut(&str) -> AppResult<String>) -> AppResult<()> {
        for node in &mut self.nodes {
            if let Some(reference) = node.card_ref.take() {
                node.card_ref = Some(f(&reference)?);
            }
        }
        Ok(())
    }
}

fn required(field: &str, len: usize, max: usize) -> AppResult<()> {
    if len == 0 {
        return Err(invalid(format!("{field} must not be empty")));
    }
    if len > max {
        return Err(invalid(format!("{field} has more than {max} items")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(edges: &str) -> Diagram {
        serde_json::from_str(&format!(
            r#"{{"kind":"flow","nodes":[{{"id":"a","label":"A"}},{{"id":"b","label":"B"}}],"edges":{edges}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn graph_edges_must_point_to_nodes() {
        assert!(flow(r#"[{"from":"a","to":"b"}]"#).validate().is_ok());
        assert!(flow(r#"[{"from":"a","to":"zz"}]"#).validate().is_err());
        assert!(flow(r#"[{"from":"a","to":"a"}]"#).validate().is_err());
        assert!(flow(r#"[{"from":"a","to":"b"},{"from":"a","to":"b"}]"#).validate().is_err());
    }

    #[test]
    fn diagrams_only_on_mechanisms() {
        let payload = CardPayload { diagram: Some(flow("[]")), ..Default::default() };
        assert!(payload.validate(CardType::Mechanism).is_ok());
        assert!(payload.validate(CardType::Decision).is_err());
    }

    #[test]
    fn unknown_payload_fields_are_rejected() {
        let parsed: Result<CardPayload, _> = serde_json::from_str(r#"{"script":"<b>x</b>"}"#);
        assert!(parsed.is_err());
    }

    #[test]
    fn actions_default_to_unknown_status() {
        let payload = CardPayload::default().normalized(CardType::Action);
        assert_eq!(payload.action_status, Some(ActionStatus::Unknown));
        assert!(CardPayload { action_status: Some(ActionStatus::Done), ..Default::default() }
            .validate(CardType::Fact)
            .is_err());
    }
}
