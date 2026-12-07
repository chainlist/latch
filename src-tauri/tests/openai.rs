//! The OpenAI provider end to end, against a local server that answers like
//! the Responses API: one request per step of a run, each on its own model.
//! Nothing leaves the machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use serde_json::{json, Value};
use vestige_lib::db::Db;
use vestige_lib::domain::{PipelineStep, RunStatus, StepStatus, SCHEMA_VERSION};
use vestige_lib::integration::pipeline::{self, CaptureInput, RunView};
use vestige_lib::provider::openai::OpenAi;
use vestige_lib::provider::settings::StepModels;
use vestige_lib::services::Services;

const KEY: &str = "sk-test-local-only";
const SOURCE: &str =
    "Deal Service review, Nov 30.\nThe domain list will be kept inside the RTB core for the first step.";

type Respond = Box<dyn FnOnce(&str) -> Value + Send>;

/// Serves one request with `status` and the body `respond` makes from the
/// request's body; the handle returns the raw request it received.
fn serve_once(status: u16, respond: impl FnOnce(&str) -> Value + Send + 'static) -> (String, JoinHandle<String>) {
    let (base_url, handle) = serve(vec![(status, Box::new(respond))]);
    (base_url, thread::spawn(move || handle.join().unwrap().remove(0)))
}

/// Serves one request per answer, in order; the handle returns the raw
/// requests received.
fn serve(answers: Vec<(u16, Respond)>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        answers.into_iter().map(|(status, respond)| answer_one(&listener, status, respond)).collect()
    });
    (base_url, handle)
}

fn answer_one(listener: &TcpListener, status: u16, respond: Respond) -> String {
    let (stream, _) = listener.accept().unwrap();
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
        }
        request.push_str(&line);
        if line == "\r\n" || line.is_empty() {
            break;
        }
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload).unwrap();
    let payload = String::from_utf8(payload).unwrap();
    let text = respond(&payload).to_string();
    request.push_str(&payload);
    let response = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    reader.get_mut().write_all(response.as_bytes()).unwrap();
    request
}

fn body_of(request: &str) -> Value {
    serde_json::from_str(&request[request.find("\r\n\r\n").unwrap() + 4..]).unwrap()
}

/// The step a request is for, by the name of the schema it asks for.
fn step_of(body: &Value) -> PipelineStep {
    match body["text"]["format"]["name"].as_str().unwrap() {
        "knowledge_extraction" => PipelineStep::Extraction,
        "knowledge_integration" => PipelineStep::Integration,
        "knowledge_visuals" => PipelineStep::Visuals,
        other => panic!("unexpected schema {other}"),
    }
}

/// The input JSON a request sends.
fn input_of(body: &Value) -> Value {
    serde_json::from_str(body["input"].as_str().unwrap()).unwrap()
}

/// What OpenAI reports a step's answer consumed: a different amount per step.
fn reported_usage(step: PipelineStep) -> Value {
    let (input, cached, output) = match step {
        PipelineStep::Extraction => (4_000, 0, 3_000),
        PipelineStep::Integration => (6_000, 2_000, 2_500),
        PipelineStep::Visuals => (3_000, 0, 1_500),
    };
    json!({ "input_tokens": input, "input_tokens_details": { "cached_tokens": cached },
            "output_tokens": output, "output_tokens_details": { "reasoning_tokens": 400 },
            "total_tokens": input + output })
}

/// A Responses API answer whose message carries `answer` as JSON text.
fn response(step: PipelineStep, answer: Value) -> Value {
    json!({
        "id": "resp_test",
        "status": "completed",
        "output": [
            { "type": "reasoning", "id": "rs_test", "summary": [] },
            { "type": "message", "role": "assistant", "status": "completed",
              "content": [{ "type": "output_text", "text": answer.to_string(), "annotations": [] }] }
        ],
        "usage": reported_usage(step)
    })
}

/// What a model would answer to `request_body`, at whichever step it asks
/// for. It cites the source by the id the input gives.
fn model(request_body: &str) -> Value {
    let body: Value = serde_json::from_str(request_body).unwrap();
    let step = step_of(&body);
    let source_id = input_of(&body)["source"]["id"].as_str().unwrap().to_string();
    let answer = match step {
        PipelineStep::Extraction => json!({
            "schema_version": SCHEMA_VERSION,
            "source_id": source_id,
            "evidence": [{ "id": "ev_1", "quote": "The domain list will be kept inside the RTB core for the first step",
                           "timestamp": null, "url": null }],
            "units": [{ "id": "k_1", "description": "The domain list stays in the RTB core for the first step (agreed).",
                        "evidence_ids": ["ev_1"] }],
        }),
        PipelineStep::Integration => json!({
            "schema_version": SCHEMA_VERSION,
            "source_id": source_id,
            "operations": [
                { "type": "create_subject", "temp_id": "tmp_s1", "title": "Deal Service", "description": "" },
                { "type": "create_zone", "temp_id": "tmp_z1", "subject_id": "tmp_s1", "title": "Architecture",
                  "description": "" },
                { "type": "create_card", "temp_id": "tmp_c1", "primary_zone_id": "tmp_z1", "content": {
                    "card_type": "decision", "title": "Domain list boundary",
                    "summary": "Keep the domain list in RTB core initially.", "rationale": null,
                    "epistemic_status": "agreed", "lifecycle_status": "active", "effective_date": null,
                    "claims": [{ "text": "The domain list stays in the RTB core for the first step.",
                                 "epistemic_status": "agreed", "evidence_ids": ["ev_1"] }],
                    "action": null } }
            ],
            "coverage": [{ "knowledge_id": "k_1", "disposition": "created", "target_ids": ["tmp_c1"], "reason": null }],
            "warnings": []
        }),
        PipelineStep::Visuals => json!({
            "schema_version": SCHEMA_VERSION,
            "source_id": source_id,
            "visuals": [{ "temp_id": "tmp_v1", "visual_id": null, "expected_revision": null,
                "reason": "First overview of the zone.",
                "visual": { "title": "Domain list placement", "scope": "zone", "owner_id": "tmp_z1",
                    "type": "architecture", "state": "current", "conceptual": false, "knowledge_refs": ["tmp_c1"],
                    "nodes": [{ "id": "rtb", "label": "RTB core", "knowledge_refs": ["tmp_c1"] },
                              { "id": "list", "label": "Domain list", "knowledge_refs": ["tmp_c1"] }],
                    "edges": [{ "source": "list", "target": "rtb", "label": "stays in", "directed": true,
                                "inferred": false, "knowledge_refs": ["tmp_c1"] }],
                    "groups": [], "data": [] } }],
            "warnings": []
        }),
    };
    response(step, answer)
}

/// A server that answers like the model for each request in turn.
fn serve_model(requests: usize) -> (String, JoinHandle<Vec<String>>) {
    serve((0..requests).map(|_| (200, Box::new(model) as Respond)).collect())
}

fn services_with(base_url: &str) -> Services {
    let provider = OpenAi::new(KEY.into(), StepModels::default()).with_base_url(base_url);
    Services::new(Db::in_memory().unwrap(), Arc::new(provider))
}

fn count(services: &Services, table: &str) -> i64 {
    services.db.read(|c| Ok(c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))?)).unwrap()
}

fn capture(services: &Services) -> RunView {
    pipeline::capture(services, CaptureInput { text: SOURCE.into(), ..Default::default() }).unwrap().run.unwrap()
}

fn statuses(run: &RunView) -> Vec<(PipelineStep, StepStatus)> {
    run.steps.iter().map(|step| (step.step, step.status)).collect()
}

#[test]
fn a_capture_runs_each_step_on_its_own_model() {
    let (base_url, server) = serve_model(3);
    let services = services_with(&base_url);

    let run = capture(&services);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    use PipelineStep::*;
    assert_eq!(
        statuses(&run),
        [(Extraction, StepStatus::Done), (Integration, StepStatus::Done), (Visuals, StepStatus::Done)]
    );
    assert_eq!((count(&services, "subjects"), count(&services, "cards"), count(&services, "evidence")), (1, 1, 1));
    assert_eq!(count(&services, "visuals"), 1);
    assert_eq!(run.coverage.created, 1);

    // Each step records its own model, tokens and cost.
    let models: Vec<&str> = run.steps.iter().map(|step| step.usage.as_ref().unwrap().model.as_str()).collect();
    assert_eq!(models, ["gpt-6-luna", "gpt-6.1-terra", "gpt-6-luna"]);
    let integration = run.steps[1].usage.as_ref().unwrap();
    assert_eq!(
        (integration.input_tokens, integration.cached_input_tokens, integration.output_tokens),
        (6_000, 2_000, 2_500)
    );
    let costs: Vec<f64> =
        run.steps.iter().map(|step| step.usage.as_ref().unwrap().estimated_cost_usd.unwrap()).collect();
    // Luna: 4k in at $0.10, 3k out at $0.50. Terra: 4k fresh at $1, 2k cached
    // at $0.05, 2.5k out at $5. Luna: 3k in, 1.5k out (per million).
    for (cost, expected) in costs.iter().zip([0.0019, 0.0166, 0.00105]) {
        assert!((cost - expected).abs() < 1e-9, "{costs:?}");
    }

    let requests = server.join().unwrap();
    let bodies: Vec<Value> = requests.iter().map(|request| body_of(request)).collect();
    for (request, body) in requests.iter().zip(&bodies) {
        assert!(request.starts_with("POST /v1/responses "));
        assert!(request.contains(&format!("Bearer {KEY}")));
        assert_eq!(body["store"], false, "OpenAI must not keep the request");
        assert_eq!(body["reasoning"]["effort"], "low", "default reasoning spent most of the cost");
        assert_eq!(body["text"]["format"]["strict"], true);
        assert!(body["instructions"].as_str().unwrap().starts_with("# Knowledge integration engine V2"));
    }
    let names: Vec<&str> = bodies.iter().map(|body| body["text"]["format"]["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["knowledge_extraction", "knowledge_integration", "knowledge_visuals"]);
    assert_eq!(bodies.iter().map(|body| body["model"].as_str().unwrap()).collect::<Vec<_>>(), models);

    // Only extraction reads the source text; integration works from what it
    // extracted, visuals from the zone it changed.
    let inputs: Vec<Value> = bodies.iter().map(input_of).collect();
    assert_eq!(inputs[0]["source"]["raw_text"], SOURCE);
    assert!(inputs[0].get("existing_knowledge").is_none());
    assert!(inputs[1]["source"].get("raw_text").is_none());
    assert_eq!(inputs[1]["extraction"]["units"][0]["id"], "k_1");
    assert_eq!(
        inputs[1]["extraction"]["evidence"][0]["quote"],
        "The domain list will be kept inside the RTB core for the first step"
    );
    assert!(inputs[1]["existing_knowledge"]["subjects"].is_array());
    assert!(inputs[2]["source"].get("raw_text").is_none());
    assert_eq!(inputs[2]["affected"]["zones"][0]["id"], "tmp_z1", "new zones are named as step 2 named them");
    assert_eq!(inputs[2]["affected"]["cards"][0]["id"], "tmp_c1");
}

#[test]
fn an_openai_failure_keeps_the_source_and_changes_nothing() {
    let error =
        json!({ "error": { "message": format!("Incorrect API key provided: {KEY}"), "code": "invalid_api_key" } });
    let (base_url, server) = serve_once(401, move |_| error);
    let services = services_with(&base_url);

    let run = capture(&services);
    server.join().unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    let reason = run.error.unwrap();
    assert!(reason.contains("API key") && !reason.contains(KEY), "{reason}");
    assert_eq!(run.steps.len(), 1, "integration is never asked");
    assert_eq!(run.steps[0].status, StepStatus::Failed);
    assert!(run.steps[0].usage.is_none(), "a refused request is not billed");
    assert_eq!((count(&services, "sources"), count(&services, "subjects")), (1, 0));
}

#[test]
fn a_cut_off_answer_fails_but_every_step_shows_what_it_cost() {
    let cut = json!({ "status": "incomplete", "incomplete_details": { "reason": "max_output_tokens" },
                      "output": [], "usage": reported_usage(PipelineStep::Integration) });
    let (base_url, server) = serve(vec![(200, Box::new(model)), (200, Box::new(move |_| cut))]);
    let services = services_with(&base_url);

    let run = capture(&services);
    server.join().unwrap();
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.as_deref().unwrap().contains("cut off"));
    assert_eq!(
        statuses(&run),
        [(PipelineStep::Extraction, StepStatus::Done), (PipelineStep::Integration, StepStatus::Failed)]
    );
    let outputs: Vec<Option<u64>> = run.steps.iter().map(|step| step.usage.as_ref().map(|u| u.output_tokens)).collect();
    assert_eq!(outputs, [Some(3_000), Some(2_500)], "billed, so recorded");
    assert_eq!(count(&services, "subjects"), 0);
}

#[test]
fn a_failed_visuals_call_does_not_fail_the_run() {
    let down = json!({ "error": { "message": "The server had an error", "type": "server_error" } });
    let (base_url, server) =
        serve(vec![(200, Box::new(model)), (200, Box::new(model)), (500, Box::new(move |_| down))]);
    let services = services_with(&base_url);

    let run = capture(&services);
    server.join().unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    assert_eq!(run.steps[2].status, StepStatus::Failed);
    assert!(run.steps[2].error.as_deref().unwrap().contains("unavailable"), "{:?}", run.steps[2].error);
    assert_eq!((count(&services, "cards"), count(&services, "visuals")), (1, 0));
}

#[test]
fn a_model_without_reasoning_is_asked_again_without_it() {
    let refused = json!({ "error": {
        "message": "Unsupported parameter: 'reasoning.effort' is not supported with this model.",
        "type": "invalid_request_error", "param": "reasoning.effort", "code": "unsupported_parameter" } });
    let (base_url, server) = serve(vec![
        (400, Box::new(move |_| refused)),
        (200, Box::new(model)),
        (200, Box::new(model)),
        (200, Box::new(model)),
    ]);
    let services = services_with(&base_url);

    let run = capture(&services);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    let requests = server.join().unwrap();
    assert_eq!(body_of(&requests[0])["reasoning"]["effort"], "low");
    assert!(body_of(&requests[1]).get("reasoning").is_none());
}

#[test]
fn the_connection_check_asks_about_each_model_and_sends_no_knowledge() {
    let described = |_: &str| json!({ "object": "model" });
    let (base_url, server) = serve(vec![(200, Box::new(described)), (200, Box::new(described))]);
    OpenAi::new(KEY.into(), StepModels::default()).with_base_url(&base_url).check().unwrap();
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /v1/models/gpt-6-luna "));
    assert!(requests[1].starts_with("GET /v1/models/gpt-6.1-terra "));
    assert!(requests.iter().all(|request| request.ends_with("\r\n\r\n")), "a check has no body");
}
