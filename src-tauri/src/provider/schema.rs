//! The JSON Schemas of the provider contract, one per pipeline step, sent as
//! the strict structured output format to models that support it.
//!
//! `knowledge-integration.schema.json` is authoritative. It holds each step's
//! root under `steps` and the definitions they share under `$defs`; a step's
//! schema is its root plus the definitions it reaches, sent as they are. The
//! tests prove that `integration::proposal` accepts every shape each step
//! allows, that every step stays within the strict subset (every object
//! closed and fully required) and that the prepared sample answers conform.

use serde_json::{Map, Value};

use crate::domain::PipelineStep;
use crate::error::{AppError, AppResult};

const SCHEMA: &str = include_str!("knowledge-integration.schema.json");

/// The schema's name in a structured output request.
pub fn name(step: PipelineStep) -> &'static str {
    match step {
        PipelineStep::Extraction => "knowledge_extraction",
        PipelineStep::Integration => "knowledge_integration",
        PipelineStep::Visuals => "knowledge_visuals",
    }
}

/// Parsed on demand: it is small, and nothing keeps it in memory.
pub fn schema_for(step: PipelineStep) -> AppResult<Value> {
    let bundled = || AppError::Internal(format!("The bundled schema has no valid '{}' step", step.as_str()));
    let file: Value = serde_json::from_str(SCHEMA)
        .map_err(|e| AppError::Internal(format!("The bundled schema is not valid JSON: {e}")))?;
    let mut root = file["steps"].get(step.as_str()).cloned().ok_or_else(bundled)?;
    let defs = file["$defs"].as_object().ok_or_else(bundled)?;
    let mut reached: Vec<&str> = Vec::new();
    let mut pending = references(&root);
    while let Some(name) = pending.pop() {
        if reached.contains(&name) {
            continue;
        }
        let def = defs.get(name).ok_or_else(|| AppError::Internal(format!("The bundled schema has no '{name}'")))?;
        reached.push(name);
        pending.extend(references(def));
    }
    // Keys come out sorted, so every call sends the same bytes and the
    // instructions plus schema prefix stays cached.
    let own: Map<String, Value> =
        defs.iter().filter(|(name, _)| reached.contains(&name.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    root.as_object_mut().ok_or_else(bundled)?.insert("$defs".into(), Value::Object(own));
    Ok(root)
}

/// The definitions a subschema names, such as `claim` for `#/$defs/claim`.
fn references(schema: &Value) -> Vec<&str> {
    match schema {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, value)| match (key.as_str(), value.as_str()) {
                ("$ref", Some(reference)) => reference.strip_prefix("#/$defs/").into_iter().collect(),
                _ => references(value),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(references).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fixtures::SAMPLES;
    use crate::integration::proposal::{self, ExtractionAnswer, IntegrationAnswer, VisualsAnswer};

    const KEYWORDS: &[&str] =
        &["type", "properties", "required", "additionalProperties", "items", "anyOf", "enum", "$ref", "$defs"];

    fn schema(step: PipelineStep) -> Value {
        schema_for(step).unwrap()
    }

    /// The subschema a `$ref` such as `#/$defs/claim` points to.
    fn target<'a>(root: &'a Value, reference: &str) -> &'a Value {
        let name = reference.strip_prefix("#/$defs/").unwrap_or_else(|| panic!("unsupported $ref {reference}"));
        root["$defs"].get(name).unwrap_or_else(|| panic!("dangling $ref {reference}"))
    }

    /// Every subschema, wherever it sits.
    fn walk<'a>(schema: &'a Value, out: &mut Vec<&'a Value>) {
        out.push(schema);
        let children = ["properties", "$defs"]
            .iter()
            .filter_map(|key| schema.get(*key).and_then(Value::as_object))
            .flat_map(|map| map.values())
            .chain(schema.get("items"))
            .chain(schema.get("anyOf").and_then(Value::as_array).into_iter().flatten());
        for child in children {
            walk(child, out);
        }
    }

    /// An instance of `schema`. `pick` chooses the `anyOf` branch and the
    /// `enum` value, so a few picks cover every alternative. A list whose
    /// items are alternatives (the operations) gets one item per branch.
    fn instance(schema: &Value, root: &Value, pick: usize) -> Value {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            return instance(target(root, reference), root, pick);
        }
        if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
            return instance(&branches[pick % branches.len()], root, pick);
        }
        if let Some(values) = schema.get("enum").and_then(Value::as_array) {
            return values[pick % values.len()].clone();
        }
        match schema["type"].as_str() {
            Some("object") => Value::Object(
                schema["properties"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(name, property)| (name.clone(), instance(property, root, pick)))
                    .collect::<Map<_, _>>(),
            ),
            Some("array") => {
                let items = &schema["items"];
                match items.get("anyOf").and_then(Value::as_array) {
                    Some(branches) => Value::Array(branches.iter().map(|b| instance(b, root, pick)).collect()),
                    None => Value::Array(vec![instance(items, root, pick)]),
                }
            }
            Some("string") => json!("tmp_x"),
            Some("integer") => json!(1),
            Some("number") => json!(1.5),
            Some("boolean") => json!(pick % 2 == 0),
            Some("null") => Value::Null,
            other => panic!("unexpected type {other:?}"),
        }
    }

    /// Whether `value` conforms to `schema`, for the keywords the schema uses.
    fn conforms(schema: &Value, root: &Value, value: &Value) -> Result<(), String> {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            return conforms(target(root, reference), root, value);
        }
        if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
            let errors: Vec<String> = branches.iter().filter_map(|b| conforms(b, root, value).err()).collect();
            return if errors.len() < branches.len() { Ok(()) } else { Err(errors.join(" | ")) };
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
            if !allowed.contains(value) {
                return Err(format!("{value} is not one of {allowed:?}"));
            }
        }
        let fits = match schema["type"].as_str() {
            Some("null") => value.is_null(),
            Some("string") => value.is_string(),
            Some("boolean") => value.is_boolean(),
            Some("integer") => value.is_i64() || value.is_u64(),
            Some("number") => value.is_number(),
            Some("array") => value.is_array(),
            Some("object") => value.is_object(),
            _ => false,
        };
        if !fits {
            return Err(format!("{value} is not a {}", schema["type"]));
        }
        if let (Some(items), Some(values)) = (schema.get("items"), value.as_array()) {
            for item in values {
                conforms(items, root, item)?;
            }
        }
        if let (Some(properties), Some(fields)) =
            (schema.get("properties").and_then(Value::as_object), value.as_object())
        {
            if let Some(extra) = fields.keys().find(|name| !properties.contains_key(*name)) {
                return Err(format!("unexpected property '{extra}'"));
            }
            for (name, property) in properties {
                let field = fields.get(name).ok_or_else(|| format!("missing property '{name}'"))?;
                conforms(property, root, field).map_err(|e| format!("{name}: {e}"))?;
            }
        }
        Ok(())
    }

    /// A prepared answer with its placeholders filled in.
    fn expanded(template: &str) -> Value {
        let mut out = String::new();
        let mut rest = template;
        while let Some(open) = rest.find("{{") {
            out.push_str(&rest[..open]);
            let close = rest[open..].find("}}").unwrap() + open;
            let numeric = ["{{rev:", "{{vrev:"].iter().any(|p| rest[open..].starts_with(p));
            rest = &rest[close + 2..];
            // A quoted revision placeholder expands to a bare number.
            if numeric && out.ends_with('"') && rest.starts_with('"') {
                out.pop();
                rest = &rest[1..];
            }
            out.push_str(if numeric { "1" } else { "id" });
        }
        out.push_str(rest);
        serde_json::from_str(&out).unwrap()
    }

    #[test]
    fn every_step_is_strict_and_uses_only_supported_keywords() {
        for step in PipelineStep::ALL {
            let root = schema(step);
            let mut nodes = Vec::new();
            walk(&root, &mut nodes);
            for node in nodes {
                if let Some(unknown) = node.as_object().unwrap().keys().find(|k| !KEYWORDS.contains(&k.as_str())) {
                    panic!("{step:?}: unsupported keyword {unknown} in {node}");
                }
                if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
                    target(&root, reference);
                }
                if node["type"] == "object" {
                    let properties: Vec<&String> = node["properties"].as_object().unwrap().keys().collect();
                    let required: Vec<&str> =
                        node["required"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                    assert_eq!(properties.len(), required.len(), "{node}");
                    assert!(properties.iter().all(|p| required.contains(&p.as_str())), "{node}");
                    assert_eq!(node["additionalProperties"], json!(false), "{node}");
                }
            }
        }
    }

    #[test]
    fn every_definition_belongs_to_a_step_and_each_step_gets_only_its_own() {
        let file: Value = serde_json::from_str(SCHEMA).unwrap();
        let mut used: Vec<String> = Vec::new();
        for step in PipelineStep::ALL {
            used.extend(schema(step)["$defs"].as_object().unwrap().keys().cloned());
        }
        for name in file["$defs"].as_object().unwrap().keys() {
            assert!(used.contains(name), "'{name}' is defined but no step uses it");
        }
        let extraction = schema(PipelineStep::Extraction);
        assert_eq!(extraction["$defs"].as_object().unwrap().keys().collect::<Vec<_>>(), ["evidence", "unit"]);
        assert!(schema(PipelineStep::Integration)["$defs"].get("visual").is_none());
        assert!(schema(PipelineStep::Visuals)["$defs"].get("card_content").is_none());
    }

    #[test]
    fn the_answer_types_accept_every_shape_each_step_allows() {
        // 8 picks cover the longest enum (7 values) and both sides of every
        // nullable field.
        for pick in 0..8 {
            let shape = |step| {
                let root = schema(step);
                let value = instance(&root, &root, pick);
                conforms(&root, &root, &value).unwrap();
                value.to_string()
            };
            let extraction: ExtractionAnswer = proposal::parse(&shape(PipelineStep::Extraction)).unwrap();
            assert_eq!(extraction.units.len(), 1);
            let integration: IntegrationAnswer =
                proposal::parse(&shape(PipelineStep::Integration)).unwrap_or_else(|e| panic!("pick {pick}: {e}"));
            assert_eq!(integration.operations.len(), 9);
            let visuals: VisualsAnswer = proposal::parse(&shape(PipelineStep::Visuals)).unwrap();
            assert_eq!(visuals.visuals.len(), 1);
        }
    }

    #[test]
    fn every_prepared_answer_conforms() {
        for sample in SAMPLES {
            let answers = sample.answers;
            let steps = [
                (PipelineStep::Extraction, Some(answers.extraction)),
                (PipelineStep::Integration, Some(answers.integration)),
                (PipelineStep::Visuals, answers.visuals),
            ];
            for (step, template) in steps {
                let Some(template) = template else { continue };
                let root = schema(step);
                conforms(&root, &root, &expanded(template))
                    .unwrap_or_else(|e| panic!("{} ({}): {e}", sample.title, step.as_str()));
            }
        }
    }
}
