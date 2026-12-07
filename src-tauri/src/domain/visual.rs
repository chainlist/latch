//! Visuals: diagrams and data views that sum up cards at the subject, zone
//! or card level (`visual_versions.content_json`). They are data drawn by the
//! app's own components; a model never sends markup or layout.
//!
//! Like card payloads, these types read a proposal in snake_case and are
//! stored and sent to the webview in camelCase.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::limits::*;
use super::{check, VisualState, VisualType};
use crate::error::{invalid, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualContent {
    pub title: String,
    #[serde(rename = "type")]
    pub visual_type: VisualType,
    pub state: VisualState,
    /// Drawn as a concept rather than a literal map of the system.
    pub conceptual: bool,
    /// Every card the visual draws on, its elements' references included.
    #[serde(alias = "knowledge_refs")]
    pub knowledge_refs: Vec<String>,
    #[serde(default)]
    pub nodes: Vec<VisualNode>,
    #[serde(default)]
    pub edges: Vec<VisualEdge>,
    #[serde(default)]
    pub groups: Vec<VisualGroup>,
    #[serde(default)]
    pub data: Vec<VisualDatum>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualNode {
    pub id: String,
    pub label: String,
    #[serde(default, alias = "knowledge_refs")]
    pub knowledge_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualEdge {
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub label: Option<String>,
    pub directed: bool,
    /// A link the model inferred rather than one the source states.
    pub inferred: bool,
    #[serde(default, alias = "knowledge_refs")]
    pub knowledge_refs: Vec<String>,
}

/// Nodes drawn inside one boundary (a transaction, a team, a system).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualGroup {
    pub id: String,
    pub label: String,
    #[serde(alias = "node_ids")]
    pub node_ids: Vec<String>,
    #[serde(default, alias = "knowledge_refs")]
    pub knowledge_refs: Vec<String>,
}

/// One row of a data visual: a label with whichever of value, unit, date and
/// text the source supports. `series` names the column of a comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualDatum {
    pub label: String,
    #[serde(default)]
    pub series: Option<String>,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default, alias = "knowledge_refs")]
    pub knowledge_refs: Vec<String>,
}

impl VisualContent {
    pub fn validate(&self) -> AppResult<()> {
        check::text("visual title", &self.title, TITLE_MAX)?;
        let kind = self.visual_type.as_str();
        if self.visual_type.is_graph() {
            if !self.data.is_empty() {
                return Err(invalid(format!("A {kind} visual draws nodes and edges: its data must be empty")));
            }
            check::some_items("visual nodes", &self.nodes, VISUAL_NODES_MAX)?;
            check::max_items("visual edges", &self.edges, VISUAL_EDGES_MAX)?;
            check::max_items("visual groups", &self.groups, VISUAL_GROUPS_MAX)?;
            self.validate_graph()?;
        } else {
            if !self.nodes.is_empty() || !self.edges.is_empty() || !self.groups.is_empty() {
                return Err(invalid(format!("A {kind} visual shows data: its nodes, edges and groups must be empty")));
            }
            check::some_items("visual data", &self.data, VISUAL_DATA_MAX)?;
            for datum in &self.data {
                check::text("datum label", &datum.label, LABEL_MAX)?;
                check::optional_text("datum series", datum.series.as_deref(), LABEL_MAX)?;
                check::optional_text("datum unit", datum.unit.as_deref(), LABEL_MAX)?;
                check::optional_text("datum date", datum.date.as_deref(), LABEL_MAX)?;
                check::optional_text("datum text", datum.text.as_deref(), TEXT_MAX)?;
                if datum.value.is_some_and(|v| !v.is_finite()) {
                    return Err(invalid("Datum values must be finite numbers"));
                }
            }
        }
        for refs in self.ref_lists() {
            check::max_items("visual knowledge_refs", refs, VISUAL_REFS_MAX)?;
        }
        Ok(())
    }

    fn validate_graph(&self) -> AppResult<()> {
        let mut nodes = HashSet::new();
        for node in &self.nodes {
            check::id("Visual node id", &node.id)?;
            if !nodes.insert(node.id.as_str()) {
                return Err(invalid(format!("Duplicate visual node id '{}'", node.id)));
            }
            check::text("node label", &node.label, LABEL_MAX)?;
        }
        let mut edges = HashSet::new();
        for edge in &self.edges {
            let name = format!("{} -> {}", edge.source, edge.target);
            if !nodes.contains(edge.source.as_str()) || !nodes.contains(edge.target.as_str()) {
                return Err(invalid(format!("Visual edge {name} points to an unknown node")));
            }
            // A state may transition to itself; elsewhere a loop says nothing.
            if edge.source == edge.target && self.visual_type != VisualType::StateMachine {
                return Err(invalid(format!("Visual edge {name} is a loop")));
            }
            if !edges.insert((edge.source.as_str(), edge.target.as_str(), edge.label.as_deref())) {
                return Err(invalid(format!("Duplicate visual edge {name}")));
            }
            check::optional_text("edge label", edge.label.as_deref(), LABEL_MAX)?;
        }
        let mut groups = HashSet::new();
        for group in &self.groups {
            check::id("Visual group id", &group.id)?;
            if !groups.insert(group.id.as_str()) {
                return Err(invalid(format!("Duplicate visual group id '{}'", group.id)));
            }
            check::text("group label", &group.label, LABEL_MAX)?;
            check::some_items("group node_ids", &group.node_ids, VISUAL_NODES_MAX)?;
            if let Some(unknown) = group.node_ids.iter().find(|id| !nodes.contains(id.as_str())) {
                return Err(invalid(format!("Visual group '{}' contains unknown node '{unknown}'", group.id)));
            }
        }
        Ok(())
    }

    fn ref_lists(&self) -> impl Iterator<Item = &Vec<String>> {
        std::iter::once(&self.knowledge_refs)
            .chain(self.nodes.iter().map(|n| &n.knowledge_refs))
            .chain(self.edges.iter().map(|e| &e.knowledge_refs))
            .chain(self.groups.iter().map(|g| &g.knowledge_refs))
            .chain(self.data.iter().map(|d| &d.knowledge_refs))
    }

    /// Rewrites every card reference (a proposal ref to a durable id), then
    /// makes the visual's own list hold each element's references once.
    pub fn resolve_refs(&mut self, mut resolve: impl FnMut(&str) -> AppResult<String>) -> AppResult<()> {
        let lists = std::iter::once(&mut self.knowledge_refs)
            .chain(self.nodes.iter_mut().map(|n| &mut n.knowledge_refs))
            .chain(self.edges.iter_mut().map(|e| &mut e.knowledge_refs))
            .chain(self.groups.iter_mut().map(|g| &mut g.knowledge_refs))
            .chain(self.data.iter_mut().map(|d| &mut d.knowledge_refs));
        for list in lists {
            for reference in list.iter_mut() {
                *reference = resolve(reference)?;
            }
            dedupe(list);
        }
        let elements: Vec<String> = self.ref_lists().skip(1).flatten().cloned().collect();
        self.knowledge_refs.extend(elements);
        dedupe(&mut self.knowledge_refs);
        if self.knowledge_refs.is_empty() {
            return Err(invalid(format!("The visual \"{}\" refers to no card", self.title)));
        }
        Ok(())
    }
}

/// Removes repeats, keeping the first occurrence of each value.
fn dedupe(list: &mut Vec<String>) {
    let mut seen = HashSet::new();
    list.retain(|value| seen.insert(value.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(kind: &str, edges: &str) -> VisualContent {
        serde_json::from_str(&format!(
            r#"{{"title":"T","type":"{kind}","state":"current","conceptual":false,"knowledge_refs":["c1"],
                "nodes":[{{"id":"a","label":"A","knowledge_refs":[]}},{{"id":"b","label":"B","knowledge_refs":["c2"]}}],
                "edges":{edges},"groups":[],"data":[]}}"#
        ))
        .unwrap()
    }

    fn edge(source: &str, target: &str) -> String {
        format!(
            r#"{{"source":"{source}","target":"{target}","label":null,"directed":true,"inferred":false,"knowledge_refs":[]}}"#
        )
    }

    #[test]
    fn edges_must_join_known_nodes() {
        assert!(graph("flow", &format!("[{}]", edge("a", "b"))).validate().is_ok());
        assert!(graph("flow", &format!("[{}]", edge("a", "zz"))).validate().is_err());
        assert!(graph("flow", &format!("[{},{}]", edge("a", "b"), edge("a", "b"))).validate().is_err());
    }

    #[test]
    fn only_state_machines_may_loop() {
        assert!(graph("flow", &format!("[{}]", edge("a", "a"))).validate().is_err());
        assert!(graph("state_machine", &format!("[{}]", edge("a", "a"))).validate().is_ok());
    }

    #[test]
    fn graph_and_data_visuals_do_not_mix() {
        let mut visual = graph("comparison", "[]");
        assert!(visual.validate().is_err());
        visual.nodes.clear();
        visual.data.push(VisualDatum {
            label: "Option A".into(),
            series: Some("Cost".into()),
            value: None,
            unit: None,
            date: None,
            text: Some("Low".into()),
            knowledge_refs: Vec::new(),
        });
        assert!(visual.validate().is_ok());
    }

    #[test]
    fn element_refs_join_the_visual_refs() {
        let mut visual = graph("flow", "[]");
        visual.resolve_refs(|r| Ok(format!("id-{r}"))).unwrap();
        assert_eq!(visual.knowledge_refs, vec!["id-c1", "id-c2"]);
        assert_eq!(visual.nodes[1].knowledge_refs, vec!["id-c2"]);
    }
}
