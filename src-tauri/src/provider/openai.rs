//! OpenAI as an extraction provider: the Responses API with a strict JSON
//! Schema (structured outputs) per pipeline step, so each answer is always
//! shaped like that step's contract. The application still validates every
//! part of it.
//!
//! Used only when chosen in Settings with an API key (spec 7: opt-in).
//! Requests are sent with `store: false`, so OpenAI does not keep them for
//! later retrieval. Nothing here logs the source text or the key.
//!
//! Cost: each step runs on its own model (a cheap one extracts and draws, a
//! stronger one integrates), reasoning effort is set to low (the default
//! spent most of a capture's cost on hidden reasoning), and every answer's
//! token use is returned with an estimated cost, so each run shows what each
//! step cost.

use std::time::Duration;

use serde_json::{json, Value};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::Agent;

use super::settings::StepModels;
use super::{prompt, schema, Attempt, Provider, StepRequest};
use crate::domain::run::Usage;
use crate::error::{AppError, AppResult};

/// The model of each step, in `PipelineStep::ALL` order: extraction and
/// visuals are bounded, well specified work for the cheapest model;
/// integration weighs a capture against the map and resolves conflicts, so
/// it gets the stronger one. Settings can name any other model per step.
pub const DEFAULT_MODELS: [&str; 3] = ["gpt-6-luna", "gpt-6.1-terra", "gpt-6-luna"];
/// Models suggested in Settings, best first.
pub const SUGGESTED_MODELS: &[&str] = &["gpt-6.2-sol", "gpt-6.1-terra", "gpt-6-luna"];

const API_BASE: &str = "https://api.openai.com/v1";
/// Reasoning over a long transcript can take minutes.
const PROPOSE_TIMEOUT: Duration = Duration::from_secs(6 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// Visible output plus reasoning. A large proposal stays well below it.
const MAX_OUTPUT_TOKENS: u32 = 64_000;
/// How much the model reasons before answering. The contract spells out
/// every rule, so low effort is enough; the model's default reasoned for
/// most of a capture's cost (reasoning is billed as output).
const REASONING_EFFORT: &str = "low";

/// List prices in US dollars per million tokens (standard tier, checked on
/// 2026-12-07), for the cost estimate shown with each run: (model, input,
/// cached input, output). A model missing here shows its token use without a
/// cost. Update when OpenAI changes them.
const PRICES: &[(&str, f64, f64, f64)] =
    &[("gpt-6-luna", 0.10, 0.01, 0.50), ("gpt-6.1-terra", 1.00, 0.05, 5.00), ("gpt-6.2-sol", 2.00, 0.10, 10.00)];
/// Above this many input tokens a request is billed at the long-context
/// rates: input and cached input double, output costs half as much again.
const LONG_CONTEXT_TOKENS: u64 = 272_000;

pub struct OpenAi {
    api_key: String,
    models: StepModels,
    base_url: String,
}

impl OpenAi {
    pub fn new(api_key: String, models: StepModels) -> Self {
        OpenAi { api_key, models, base_url: API_BASE.to_string() }
    }

    /// Another endpoint speaking the same API. Tests use a local server.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Confirms the key works and each step's model exists, without sending
    /// any knowledge: it only asks OpenAI to describe the models.
    pub fn check(&self) -> AppResult<()> {
        for model in self.models.distinct() {
            let url = format!("{}/models/{}", self.base_url, model);
            let response = agent(CHECK_TIMEOUT).get(&url).header("Authorization", self.authorization()).call();
            let (status, body) = read(response)?;
            if status != 200 {
                return Err(api_error(status, &body, model));
            }
        }
        Ok(())
    }

    fn authorization(&self) -> String {
        format!("Bearer {}", self.api_key)
    }

    fn body(&self, request: &StepRequest<'_>) -> AppResult<Value> {
        let step = request.step;
        Ok(json!({
            "model": self.models.of(step),
            "instructions": prompt::instructions(step),
            "input": request.input.to_string(),
            "text": {
                "format": {
                    "type": "json_schema",
                    "name": schema::name(step),
                    "strict": true,
                    "schema": schema::schema_for(step)?,
                }
            },
            "max_output_tokens": MAX_OUTPUT_TOKENS,
            "reasoning": { "effort": REASONING_EFFORT },
            "store": false,
        }))
    }

    fn post(&self, body: &Value) -> AppResult<(u16, Value)> {
        let url = format!("{}/responses", self.base_url);
        read(agent(PROPOSE_TIMEOUT).post(&url).header("Authorization", self.authorization()).send_json(body))
    }

    /// The Responses API answer, once it is a success.
    fn respond(&self, request: &StepRequest<'_>) -> AppResult<Value> {
        let mut body = self.body(request)?;
        let (mut status, mut answer) = self.post(&body)?;
        if status == 400 && rejects_reasoning(&answer) {
            // A model without reasoning refuses the setting. A refused
            // request is not billed, so asking again costs nothing.
            if let Some(fields) = body.as_object_mut() {
                fields.remove("reasoning");
            }
            (status, answer) = self.post(&body)?;
        }
        if status != 200 {
            return Err(api_error(status, &answer, self.models.of(request.step)));
        }
        Ok(answer)
    }
}

impl Provider for OpenAi {
    fn answer(&self, request: &StepRequest<'_>) -> Attempt {
        match self.respond(request) {
            // Billed even when the answer is unusable (cut off, refused).
            Ok(answer) => Attempt { usage: usage(&answer, self.models.of(request.step)), answer: output_text(&answer) },
            Err(error) => Attempt::unmetered(Err(error)),
        }
    }
}

/// Whether a 400 answer says the model does not take `reasoning`.
fn rejects_reasoning(body: &Value) -> bool {
    let error = &body["error"];
    error["param"].as_str().is_some_and(|param| param.starts_with("reasoning"))
        || error["message"].as_str().is_some_and(|message| message.contains("reasoning"))
}

/// The tokens an answer consumed, priced when the model's price is known.
fn usage(response: &Value, model: &str) -> Option<Usage> {
    let reported = response.get("usage").filter(|usage| usage.is_object())?;
    let count = |value: &Value| value.as_u64().unwrap_or(0);
    let mut usage = Usage {
        model: model.to_string(),
        input_tokens: count(&reported["input_tokens"]),
        cached_input_tokens: count(&reported["input_tokens_details"]["cached_tokens"]),
        output_tokens: count(&reported["output_tokens"]),
        reasoning_tokens: count(&reported["output_tokens_details"]["reasoning_tokens"]),
        estimated_cost_usd: None,
    };
    usage.estimated_cost_usd = estimated_cost(&usage);
    Some(usage)
}

/// US dollars at list price. A dated snapshot (`gpt-6.2-sol-2026-11-20`)
/// costs what its model costs.
fn estimated_cost(usage: &Usage) -> Option<f64> {
    let snapshot_of = |name: &str| {
        usage
            .model
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|date| date.starts_with(|c: char| c.is_ascii_digit()))
    };
    let (_, input, cached, output) = PRICES.iter().find(|(name, ..)| usage.model == *name || snapshot_of(name))?;
    let (input_rate, output_rate) = if usage.input_tokens > LONG_CONTEXT_TOKENS { (2.0, 1.5) } else { (1.0, 1.0) };
    let cached_tokens = usage.cached_input_tokens.min(usage.input_tokens);
    let million = |tokens: u64, price: f64| tokens as f64 * price / 1_000_000.0;
    Some(
        input_rate * (million(usage.input_tokens - cached_tokens, *input) + million(cached_tokens, *cached))
            + output_rate * million(usage.output_tokens, *output),
    )
}

fn agent(timeout: Duration) -> Agent {
    Agent::config_builder()
        .timeout_global(Some(timeout))
        // Error statuses carry a JSON explanation worth showing.
        .http_status_as_error(false)
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .new_agent()
}

/// Status and parsed body. A body that is not JSON (a proxy's error page)
/// becomes null.
fn read(response: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> AppResult<(u16, Value)> {
    let mut response = response.map_err(transport_error)?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().map_err(transport_error)?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

fn transport_error(error: ureq::Error) -> AppError {
    AppError::Provider(match error {
        ureq::Error::Timeout(_) => {
            "OpenAI did not answer in time. The capture is saved: retry, or try a faster model.".into()
        }
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
            "Could not reach OpenAI. Check the internet connection, then retry.".into()
        }
        other => format!("Could not reach OpenAI: {other}"),
    })
}

/// A readable reason for an error status. The key never appears in it: an
/// authentication failure gets our own wording, not the API's.
fn api_error(status: u16, body: &Value, model: &str) -> AppError {
    let error = &body["error"];
    let message = error["message"].as_str().unwrap_or("").trim();
    let code = error["code"].as_str().unwrap_or("");
    let kind = error["type"].as_str().unwrap_or("");
    let quota = kind == "insufficient_quota" || code.ends_with("_exceeded") || code == "credit_balance_exhausted";
    AppError::Provider(match status {
        // Both places that show these (the check in Settings, a failed
        // capture next to its Settings button) already lead to Settings.
        401 => "OpenAI rejected the API key.".into(),
        404 if code == "model_not_found" || message.contains("model") => {
            format!("OpenAI does not offer the model \"{model}\" to this key.")
        }
        429 if quota => {
            "The OpenAI account has no credit left or reached its spending limit. Check the billing settings on \
             OpenAI, then retry."
                .into()
        }
        429 => "OpenAI's rate limit was reached. Wait a moment, then retry.".into(),
        500..=599 => format!("OpenAI is unavailable right now (error {status}). Retry later."),
        _ if message.is_empty() => format!("OpenAI refused the request (error {status})."),
        _ => format!("OpenAI refused the request (error {status}): {message}"),
    })
}

/// The proposal text from a Responses API answer: the `output_text` parts of
/// its message items. Reasoning items and other outputs are ignored.
fn output_text(response: &Value) -> AppResult<String> {
    let status = response["status"].as_str().unwrap_or("completed");
    if status != "completed" {
        let reason = response["incomplete_details"]["reason"].as_str().unwrap_or(status);
        return Err(AppError::Provider(match reason {
            "max_output_tokens" => {
                "OpenAI's answer was cut off at its length limit. Try capturing a shorter text.".to_string()
            }
            "content_filter" => "OpenAI's content filter stopped the answer.".to_string(),
            other => format!("OpenAI did not finish its answer ({other})."),
        }));
    }
    let mut text = String::new();
    let messages = response["output"].as_array().into_iter().flatten().filter(|item| item["type"] == "message");
    for part in messages.flat_map(|message| message["content"].as_array().into_iter().flatten()) {
        match part["type"].as_str() {
            Some("output_text") => text.push_str(part["text"].as_str().unwrap_or("")),
            Some("refusal") => {
                let reason = part["refusal"].as_str().unwrap_or("no reason given");
                return Err(AppError::Provider(format!("OpenAI declined to process this capture: {reason}")));
            }
            _ => {}
        }
    }
    if text.trim().is_empty() {
        return Err(AppError::Provider("OpenAI returned no answer.".into()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(parts: Value) -> Value {
        json!({ "status": "completed", "output": [
            { "type": "reasoning", "summary": [] },
            { "type": "message", "role": "assistant", "content": parts }
        ]})
    }

    #[test]
    fn reads_the_text_of_message_items() {
        let response = message(json!([{ "type": "output_text", "text": "{\"schemaVersion\":1}" }]));
        assert_eq!(output_text(&response).unwrap(), "{\"schemaVersion\":1}");
    }

    #[test]
    fn refusals_and_cut_off_answers_are_errors() {
        let refusal = message(json!([{ "type": "refusal", "refusal": "Not allowed" }]));
        assert!(output_text(&refusal).unwrap_err().to_string().contains("Not allowed"));
        let cut = json!({ "status": "incomplete", "incomplete_details": { "reason": "max_output_tokens" } });
        assert!(output_text(&cut).unwrap_err().to_string().contains("cut off"));
        assert!(output_text(&json!({ "status": "completed", "output": [] })).is_err());
    }

    #[test]
    fn usage_is_read_and_priced() {
        let answer = json!({ "usage": {
            "input_tokens": 20_000, "input_tokens_details": { "cached_tokens": 4_000 },
            "output_tokens": 3_000, "output_tokens_details": { "reasoning_tokens": 1_000 } } });
        let usage = usage(&answer, "gpt-6.2-sol").unwrap();
        assert_eq!((usage.input_tokens, usage.cached_input_tokens), (20_000, 4_000));
        assert_eq!((usage.output_tokens, usage.reasoning_tokens), (3_000, 1_000));
        // 16k fresh at $2, 4k cached at $0.10, 3k out at $10 (per million).
        let cost = usage.estimated_cost_usd.unwrap();
        assert!((cost - (0.032 + 0.0004 + 0.03)).abs() < 1e-9, "{cost}");
        assert!(super::usage(&answer, "gpt-6.2-sol-2026-11-20").unwrap().estimated_cost_usd.is_some());
        assert_eq!(super::usage(&answer, "gpt-6.2-sol-mini").unwrap().estimated_cost_usd, None);
        assert_eq!(super::usage(&answer, "other").unwrap().estimated_cost_usd, None);
        assert!(super::usage(&json!({ "status": "completed" }), "gpt-6.2-sol").is_none());
    }

    #[test]
    fn each_tier_has_its_price_and_long_requests_cost_more() {
        let cost = |model: &str, input: u64, cached: u64, output: u64| {
            let answer = json!({ "usage": {
                "input_tokens": input, "input_tokens_details": { "cached_tokens": cached },
                "output_tokens": output, "output_tokens_details": { "reasoning_tokens": 0 } } });
            usage(&answer, model).unwrap().estimated_cost_usd.unwrap()
        };
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} != {b}");
        // 100k fresh, 100k cached and 100k out: a tenth of each list price.
        close(cost("gpt-6-luna", 200_000, 100_000, 100_000), 0.010 + 0.001 + 0.050);
        close(cost("gpt-6.1-terra", 200_000, 100_000, 100_000), 0.100 + 0.005 + 0.500);
        // A million of each, past the long-context threshold.
        close(cost("gpt-6.1-terra", 2_000_000, 1_000_000, 1_000_000), 2.0 * (1.00 + 0.05) + 1.5 * 5.00);
        for model in DEFAULT_MODELS.iter().chain(SUGGESTED_MODELS) {
            assert!(PRICES.iter().any(|(name, ..)| name == model), "{model} has no price");
        }
    }

    #[test]
    fn a_model_without_reasoning_is_recognized() {
        let refused = json!({ "error": {
            "message": "Unsupported parameter: 'reasoning.effort' is not supported with this model.",
            "type": "invalid_request_error", "param": "reasoning.effort", "code": "unsupported_parameter" } });
        assert!(rejects_reasoning(&refused));
        assert!(!rejects_reasoning(&json!({ "error": { "message": "Invalid schema", "param": "text" } })));
    }

    #[test]
    fn errors_are_explained_without_echoing_the_key() {
        let body =
            json!({ "error": { "message": "Incorrect API key provided: sk-abc***wxyz", "code": "invalid_api_key" } });
        let text = api_error(401, &body, "m").to_string();
        assert!(text.contains("rejected the API key") && !text.contains("sk-"));
        let quota = json!({ "error": { "type": "insufficient_quota", "code": "credit_balance_exhausted" } });
        assert!(api_error(429, &quota, "m").to_string().contains("no credit"));
        assert!(api_error(429, &Value::Null, "m").to_string().contains("rate limit"));
        let unknown = json!({ "error": { "message": "The model `x` does not exist", "code": "model_not_found" } });
        assert!(api_error(404, &unknown, "x").to_string().contains("\"x\""));
    }
}
