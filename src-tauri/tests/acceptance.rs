//! Acceptance tests of the product specification (section 9), run through
//! the real pipeline on an in-memory database with the sample map loaded.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use rusqlite::{params, OptionalExtension};
use vestige_lib::db::Db;
use vestige_lib::domain::run::StepReport;
use vestige_lib::domain::{
    CardType, EpistemicStatus, PipelineStep, RunStatus, StepStatus, VisualType, WarningKind, SCHEMA_VERSION,
};
use vestige_lib::error::AppError;
use vestige_lib::fixtures::{self, SAMPLES};
use vestige_lib::integration::context;
use vestige_lib::integration::pipeline::{self, CaptureInput, CaptureOutcome, RunView};
use vestige_lib::provider::fixture::{FixtureProvider, Prepared};
use vestige_lib::provider::Disabled;
use vestige_lib::query::{self, navigation::Location};
use vestige_lib::repo::app_state;
use vestige_lib::services::Services;

fn empty() -> Services {
    Services::new(Db::in_memory().unwrap(), Arc::new(Disabled))
}

fn loaded() -> (Services, Vec<CaptureOutcome>) {
    let services = empty();
    let outcomes = fixtures::load_samples(&services).unwrap();
    (services, outcomes)
}

fn run_of(outcome: &CaptureOutcome) -> &RunView {
    outcome.run.as_ref().expect("a capture always starts a run")
}

fn count(services: &Services, sql: &str) -> i64 {
    services.db.read(|c| Ok(c.query_row(sql, [], |row| row.get(0))?)).unwrap()
}

/// Every table that holds knowledge, for "nothing changed" checks.
fn footprint(services: &Services) -> Vec<i64> {
    [
        "subjects",
        "zones",
        "cards",
        "card_versions",
        "memberships",
        "evidence",
        "relations",
        "subject_relations",
        "visuals",
        "visual_versions",
    ]
    .iter()
    .map(|table| count(services, &format!("SELECT COUNT(*) FROM {table}")))
    .collect()
}

fn card_id(services: &Services, title: &str) -> String {
    services
        .db
        .read(|c| {
            Ok(c.query_row(
                "SELECT c.id FROM cards c JOIN card_versions v ON v.id = c.current_version_id WHERE v.title = ?1",
                params![title],
                |row| row.get(0),
            )
            .optional()?)
        })
        .unwrap()
        .unwrap_or_else(|| panic!("no card titled '{title}'"))
}

fn zone_id(services: &Services, subject: &str, zone: &str) -> String {
    services
        .db
        .read(|c| {
            Ok(c.query_row(
                "SELECT z.id FROM zones z JOIN subjects s ON s.id = z.subject_id WHERE s.title = ?1 AND z.title = ?2",
                params![subject, zone],
                |row| row.get(0),
            )?)
        })
        .unwrap()
}

fn leak(json: String) -> &'static str {
    Box::leak(json.into_boxed_str())
}

/// What the model answers at each step for the captured source: excerpts
/// and units, then operations and coverage, then visuals (none unless
/// given). Placeholders (`{{card:Title}}`, `{{rev:Title}}`...) are filled in
/// by the fixture provider.
fn answers(evidence: &str, units: &str, operations: &str, coverage: &str) -> Prepared {
    let head = format!(r#"{{"schema_version":"{SCHEMA_VERSION}","source_id":"{{{{source}}}}""#);
    Prepared {
        extraction: leak(format!(r#"{head},"evidence":{evidence},"units":{units}}}"#)),
        integration: leak(format!(r#"{head},"operations":{operations},"coverage":{coverage},"warnings":[]}}"#)),
        visuals: None,
    }
}

/// Answers without units or coverage.
fn proposal(evidence: &str, operations: &str) -> Prepared {
    answers(evidence, "[]", operations, "[]")
}

/// The visuals step's answer.
fn drawing(visuals: &str) -> &'static str {
    leak(format!(
        r#"{{"schema_version":"{SCHEMA_VERSION}","source_id":"{{{{source}}}}","visuals":{visuals},"warnings":[]}}"#
    ))
}

/// One excerpt of the captured source, cited as `id`.
fn quote(id: &str, text: &str) -> String {
    serde_json::json!({ "id": id, "quote": text, "timestamp": null, "url": null }).to_string()
}

fn provided(services: &Services, text: &'static str, answers: Prepared) -> Services {
    services.with_provider(Arc::new(FixtureProvider::new([(text, answers)])))
}

/// Captures a text with prepared answers.
fn capture(services: &Services, text: &'static str, answers: Prepared) -> CaptureOutcome {
    pipeline::capture(&provided(services, text, answers), CaptureInput { text: text.into(), ..Default::default() })
        .unwrap()
}

/// The status of each step a run went through, in order.
fn statuses(run: &RunView) -> Vec<(PipelineStep, StepStatus)> {
    run.steps.iter().map(|step| (step.step, step.status)).collect()
}

const ALL_DONE: [(PipelineStep, StepStatus); 3] = [
    (PipelineStep::Extraction, StepStatus::Done),
    (PipelineStep::Integration, StepStatus::Done),
    (PipelineStep::Visuals, StepStatus::Done),
];

#[test]
fn sample_map_loads_four_subjects() {
    let (services, outcomes) = loaded();
    assert_eq!(outcomes.len(), SAMPLES.len());
    for outcome in &outcomes {
        let run = run_of(outcome);
        assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
        assert!(!run.summary.subject_ids.is_empty());
        // The sample disclaimer is set aside on purpose, with a reason.
        assert_eq!(run.ignored.len(), 1);
        assert!(run.ignored[0].reason.is_some());
        assert_eq!(run.warnings.len(), 1);
        assert_eq!(run.steps.len(), 3);
        assert!(run.steps.iter().all(|step| step.usage.is_none()), "the fixture provider is not metered");
    }
    for outcome in &outcomes[..4] {
        assert_eq!(statuses(run_of(outcome)), ALL_DONE);
    }
    let map = services.db.read(query::map::get).unwrap();
    assert_eq!(map.subjects.len(), 4);
    assert_eq!(map.subjects.iter().map(|s| s.zone_count).sum::<usize>(), 26);
    // Now / Next / Later relates to Deal Service only by context, never as a dependency.
    assert_eq!(map.links.len(), 1);
    assert!(map.links[0].inferred);
    let colors: Vec<_> = map.subjects.iter().map(|s| s.subject.color_key.clone()).collect();
    assert_eq!(colors, ["violet", "blue", "amber", "green"]);
}

#[test]
fn overview_visuals_point_to_real_cards() {
    let (services, _) = loaded();
    let map = services.db.read(query::map::get).unwrap();
    let mut overviews = 0;
    for tile in &map.subjects {
        let view = services.db.read(|c| query::subject::get(c, &tile.subject.id)).unwrap();
        overviews += usize::from(!view.visuals.is_empty());
        for visual in &view.visuals {
            // Every reference resolves, and elements cite only what the visual cites.
            assert_eq!(visual.cards.len(), visual.content.knowledge_refs.len(), "{}", visual.content.title);
            for reference in visual.content.nodes.iter().flat_map(|n| &n.knowledge_refs) {
                assert!(visual.content.knowledge_refs.contains(reference));
            }
        }
    }
    assert_eq!(overviews, 3, "CPF, Deal Service and Now / Next / Later have an overview");

    let architecture = zone_id(&services, "Deal Service", "Architecture");
    let zone = services.db.read(|c| query::zone::get(c, &architecture)).unwrap();
    let visual = zone.visuals.first().expect("the architecture zone has its own overview");
    assert_eq!(visual.content.visual_type, VisualType::Flow);
    assert_eq!(visual.content.groups.len(), 1, "the transaction boundary is a group");
    assert!(visual.content.edges.iter().any(|e| e.inferred), "the unverified link is drawn as inferred");
}

/// A04: the same text twice changes nothing.
#[test]
fn identical_capture_is_a_no_op() {
    let (services, _) = loaded();
    let before = footprint(&services);
    let again = pipeline::capture(&services, fixtures::input(&SAMPLES[0])).unwrap();
    assert!(again.duplicate);
    assert_eq!(footprint(&services), before);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM sources"), SAMPLES.len() as i64);
}

/// A05: a variant of a known meeting enriches evidence, it duplicates nothing.
#[test]
fn transcript_variant_adds_evidence_only() {
    let (services, outcomes) = loaded();
    let run = run_of(outcomes.last().unwrap());
    let summary = &run.summary;
    assert_eq!((summary.subjects_created, summary.zones_created, summary.cards_created), (0, 0, 0));
    // Each enriched card gets a revision that cites the new excerpts too.
    assert_eq!(summary.cards_updated, 6);
    assert_eq!(summary.evidence_added, 6);
    assert_eq!(run.coverage.already_known, 6);
    assert_eq!(run.warnings[0].kind, WarningKind::PotentialDuplicate);
    // Evidence alone changes no zone's cards: no visual can be stale.
    assert_eq!(run.steps[2].status, StepStatus::Skipped);
    assert_eq!(run.summary.visuals_created + run.summary.visuals_updated, 0);

    let owner = card_id(&services, "Curation owns the Deal Service");
    let detail = services.db.read(|c| query::card::get(c, &owner)).unwrap();
    assert_eq!(detail.card.revision, 2);
    assert_eq!(detail.card.payload.claims.len(), 1, "the restated claim is not duplicated");
    assert_eq!(detail.card.payload.claims[0].evidence_ids.len(), 2, "one excerpt per source");
    assert!(detail.evidence.iter().any(|e| e.timestamp_label.is_some() && e.locator_url.is_some()));
}

/// A06: one card in two zones, and unknown values stay unknown.
#[test]
fn shared_card_is_reachable_from_both_zones() {
    let (services, _) = loaded();
    let max = card_id(&services, "Maximum possible expertise score");
    for (zone, primary) in [("Career framework", true), ("Calibration", false)] {
        let zone = zone_id(&services, "CPF Fullstack", zone);
        let view = services.db.read(|c| query::zone::get(c, &zone)).unwrap();
        let shown = view.cards.iter().find(|card| card.card.id == max).expect("card listed in the zone");
        assert_eq!(shown.is_primary, primary);
    }
    let detail = services.db.read(|c| query::card::get(c, &max)).unwrap();
    assert!(detail.card.payload.claims.iter().any(|claim| claim.text.contains("215")));
    assert_eq!(detail.also_in.len(), 1);

    let highest = card_id(&services, "Highest observed score");
    let detail = services.db.read(|c| query::card::get(c, &highest)).unwrap();
    assert!(detail.card.payload.claims.iter().any(|claim| claim.text.contains("was not shared")));

    let calibration = zone_id(&services, "CPF Fullstack", "Calibration");
    let zone = services.db.read(|c| query::zone::get(c, &calibration)).unwrap();
    let scores = zone.visuals.iter().find(|v| v.content.visual_type == VisualType::Metric).unwrap();
    assert_eq!(scores.content.data.iter().filter_map(|d| d.value).collect::<Vec<_>>(), [215.0, 186.0]);
}

/// A07: contradictory statements stay a dispute, with both sides sourced.
#[test]
fn hyperlink_color_is_disputed() {
    let (services, _) = loaded();
    let id = card_id(&services, "Final hyperlink color");
    let detail = services.db.read(|c| query::card::get(c, &id)).unwrap();
    assert_eq!(detail.card.epistemic_status, EpistemicStatus::Disputed);
    let claims = &detail.card.payload.claims;
    assert!(claims.len() >= 2);
    let shown: BTreeSet<&String> = detail.evidence.iter().map(|e| &e.id).collect();
    let cited: BTreeSet<&String> = claims.iter().flat_map(|c| &c.evidence_ids).collect();
    assert!(cited.len() >= 2, "each side keeps its own evidence");
    assert!(cited.is_subset(&shown));
    assert!(detail.visuals.iter().any(|v| v.content.visual_type == VisualType::Comparison));
}

const SUPERSEDE_TEXT: &str = "Deal Service follow-up. Both teams agreed that the domain list moves to the \
     Deal Service in the first step after all, because the RTB core team cannot maintain it.";

/// An update of the domain list card, at `status`, citing the follow-up: a
/// patch that replaces the card's one claim and keeps its type.
fn domain_list_update(status: &str) -> Prepared {
    let operation = r#"[{"type":"update_card","card_id":"{{card:Domain list stays in RTB core initially}}",
        "expected_revision":{{rev:Domain list stays in RTB core initially}},
        "reason":"Both teams agreed to move the domain list.",
        "card_type":null,"title":"Domain list moves to the Deal Service",
        "summary":"The domain list moves to the Deal Service in the first step.",
        "rationale":"The RTB core team cannot maintain it.","epistemic_status":"STATUS",
        "effective_date":null,"action":null,
        "add_claims":[{"text":"The domain list moves to the Deal Service in the first step.",
                       "epistemic_status":"STATUS","evidence_ids":["ev_1"]}],
        "change_claims":[],"remove_claims":[0]}]"#;
    let evidence = format!(
        "[{}]",
        quote("ev_1", "Both teams agreed that the domain list moves to the Deal Service in the first step after all")
    );
    proposal(&evidence, &operation.replace("STATUS", status))
}

/// A08: an explicit, agreed change creates a new revision and keeps the old.
#[test]
fn supersede_creates_a_new_revision() {
    let (services, _) = loaded();
    let outcome = capture(&services, SUPERSEDE_TEXT, domain_list_update("agreed"));
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    assert_eq!(run.summary.cards_updated, 1);
    let id = card_id(&services, "Domain list moves to the Deal Service");
    let history = services.db.read(|c| query::card::history(c, &id)).unwrap();
    // 1: the review, 2: its transcript links, 3: the follow-up.
    assert_eq!(history.len(), 3);
    let current = history.iter().find(|v| v.is_current).unwrap();
    assert_eq!(current.revision, 3);
    assert!(current.reason.is_some());
    assert_eq!(current.evidence_count, 1);
    let replaced = history.iter().find(|v| v.revision == 2).unwrap();
    assert_eq!(replaced.title, "Domain list stays in RTB core initially");
    assert_eq!(replaced.evidence_count, 2, "history keeps its evidence");
    let detail = services.db.read(|c| query::card::get(c, &id)).unwrap();
    assert_eq!(detail.card.card_type, CardType::Decision, "a patch keeps what it does not name");
    assert_eq!(detail.card.payload.claims.len(), 1);
}

/// A09: a proposal is not a decision: it cannot replace one.
#[test]
fn proposed_change_cannot_supersede() {
    let (services, _) = loaded();
    let before = footprint(&services);
    let outcome = capture(&services, SUPERSEDE_TEXT, domain_list_update("proposed"));
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.as_deref().unwrap().contains("a proposal does not replace it"), "{:?}", run.error);
    assert_eq!(footprint(&services), before);
}

const TRAINS_TEXT: &str = "A brand new topic about release trains. Trains leave every two weeks.";

fn trains(evidence: &str, second_card_zone: &str, coverage: &str) -> Prepared {
    let operations = r#"[
        {"type":"create_subject","temp_id":"tmp_s","title":"Release trains","description":""},
        {"type":"create_zone","temp_id":"tmp_z","subject_id":"tmp_s","title":"Cadence","description":""},
        {"type":"create_card","temp_id":"tmp_c","primary_zone_id":"tmp_z","content":{"card_type":"fact",
          "title":"Cadence","summary":"Every two weeks.","rationale":null,"epistemic_status":"reported",
          "lifecycle_status":"active","effective_date":null,"action":null,
          "claims":[{"text":"Trains leave every two weeks.","epistemic_status":"reported","evidence_ids":["ev_1"]}]}},
        {"type":"create_card","temp_id":"tmp_d","primary_zone_id":"ZONE","content":{"card_type":"fact",
          "title":"Weekly sync","summary":"Teams sync on trains.","rationale":null,"epistemic_status":"reported",
          "lifecycle_status":"active","effective_date":null,"action":null,
          "claims":[{"text":"Trains leave.","epistemic_status":"reported","evidence_ids":["ev_2"]}]}}]"#;
    let units = r#"[{"id":"k1","description":"Trains leave every two weeks.","evidence_ids":["ev_1"]}]"#;
    answers(evidence, units, &operations.replace("ZONE", second_card_zone), coverage)
}

/// A11: one bad part rejects the whole proposal, leaving no trace.
#[test]
fn invalid_proposal_leaves_no_trace() {
    let (services, _) = loaded();
    let before = footprint(&services);
    let valid = [quote("ev_1", "Trains leave every two weeks."), quote("ev_2", "Trains leave every")];
    let invented = [quote("ev_1", "Trains leave every two weeks."), quote("ev_2", "Trains are cancelled in August.")];
    let ignored_with_target =
        r#"[{"knowledge_id":"k1","disposition":"ignored","target_ids":["tmp_c"],"reason":"Not relevant."}]"#;
    let unknown_unit = r#"[{"knowledge_id":"k9","disposition":"created","target_ids":["tmp_c"],"reason":null}]"#;
    let cases = [
        // An invented quote: the extraction step fails, integration is never asked.
        (trains(&format!("[{}]", invented.join(",")), "tmp_z", "[]"), "Evidence 'ev_2'", PipelineStep::Extraction),
        // An unknown reference, after three valid operations.
        (
            trains(&format!("[{}]", valid.join(",")), "tmp_missing", "[]"),
            "Operation 4 (create_card)",
            PipelineStep::Integration,
        ),
        // Coverage that contradicts itself.
        (
            trains(&format!("[{}]", valid.join(",")), "tmp_z", ignored_with_target),
            "Coverage 'k1'",
            PipelineStep::Integration,
        ),
        // Coverage of a unit the extraction does not have.
        (trains(&format!("[{}]", valid.join(",")), "tmp_z", unknown_unit), "Coverage 'k9'", PipelineStep::Integration),
    ];
    for (index, (answers, place, failed)) in cases.into_iter().enumerate() {
        let text = leak(format!("{TRAINS_TEXT} Case {index}."));
        let run = run_of(&capture(&services, text, answers)).clone();
        assert_eq!(run.status, RunStatus::Failed);
        assert!(run.error.as_deref().unwrap().starts_with(place), "{:?}", run.error);
        let last = run.steps.last().unwrap();
        assert_eq!((last.step, last.status), (failed, StepStatus::Failed));
        assert_eq!(last.error, run.error);
        assert_eq!(footprint(&services), before);
    }
    assert_eq!(count(&services, "SELECT COUNT(*) FROM search_index WHERE title = 'Release trains'"), 0);
}

const REDRAWN: &str = "Deal Service: the extraction plan is redrawn to show that Curation owns the Deal Service.";
const REDRAWN_AGAIN: &str =
    "Deal Service: the extraction plan is redrawn again from an older copy, where Curation owns the Deal Service.";

/// Rewords the summaries of the two cards the extraction plan overview
/// shows, so their zones change and the visuals step runs.
fn reworded(summary: &str) -> String {
    let patch = |title: &str| {
        format!(
            r#"{{"type":"update_card","card_id":"{{{{card:{title}}}}}","expected_revision":{{{{rev:{title}}}}},
            "reason":"Reworded.","card_type":null,"title":null,"summary":"{summary}","rationale":null,
            "epistemic_status":null,"effective_date":null,"action":null,"add_claims":[],"change_claims":[],
            "remove_claims":[]}}"#
        )
    };
    format!("[{},{}]", patch("Curation owns the Deal Service"), patch("Extraction plan"))
}

/// Overviews are revised in place, never duplicated. A stale revision fails
/// the visuals step alone: the cards it was drawn for are still updated.
#[test]
fn visuals_are_revised_not_duplicated() {
    let (services, _) = loaded();
    let deal = card_id(&services, "Curation owns the Deal Service");
    let subject = services.db.read(|c| query::card::get(c, &deal)).unwrap().home.subject_id;
    let redraw = |text: &'static str, summary: &str, revision: &str| {
        let visual = r#"[{"temp_id":null,"visual_id":"{{visual:Extraction plan}}",
            "expected_revision":REVISION,"reason":"Ownership is now explicit.",
            "visual":{"title":"Extraction plan","scope":"subject","owner_id":"{{subject:Deal Service}}",
              "type":"hierarchy","state":"target","conceptual":true,"knowledge_refs":["{{card:Extraction plan}}"],
              "nodes":[{"id":"rtb","label":"RTB core today","knowledge_refs":[]},
                       {"id":"deal","label":"Deal Service, owned by Curation",
                        "knowledge_refs":["{{card:Curation owns the Deal Service}}"]}],
              "edges":[{"source":"rtb","target":"deal","label":null,"directed":true,"inferred":false,"knowledge_refs":[]}],
              "groups":[],"data":[]}}]"#;
        let answers = Prepared {
            visuals: Some(drawing(&visual.replace("REVISION", revision))),
            ..proposal("[]", &reworded(summary))
        };
        run_of(&capture(&services, text, answers)).clone()
    };
    let before = count(&services, "SELECT COUNT(*) FROM visuals");
    let run = redraw(REDRAWN, "Curation owns it.", "{{vrev:Extraction plan}}");
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    assert_eq!(statuses(&run), ALL_DONE);
    assert_eq!(run.steps[2].count, Some(1));
    assert_eq!((run.summary.visuals_created, run.summary.visuals_updated), (0, 1));
    assert_eq!(count(&services, "SELECT COUNT(*) FROM visuals"), before);
    let view = services.db.read(|c| query::subject::get(c, &subject)).unwrap();
    let plan = view.visuals.iter().find(|v| v.content.title == "Extraction plan").unwrap();
    assert_eq!(plan.revision, 2);
    assert_eq!(plan.content.knowledge_refs.len(), 2, "element references join the visual's own");

    let stale = redraw(REDRAWN_AGAIN, "Curation owns and builds it.", "1");
    assert_eq!(stale.status, RunStatus::Completed, "{:?}", stale.error);
    assert_eq!(stale.steps[2].status, StepStatus::Failed);
    assert!(stale.steps[2].error.as_deref().unwrap().contains("revision 2"), "{:?}", stale.steps[2].error);
    assert_eq!(stale.summary.cards_updated, 2);
    assert_eq!((stale.summary.visuals_created, stale.summary.visuals_updated), (0, 0));
    let card = services.db.read(|c| query::card::get(c, &deal)).unwrap().card;
    assert_eq!(card.summary, "Curation owns and builds it.");
    let view = services.db.read(|c| query::subject::get(c, &subject)).unwrap();
    assert_eq!(view.visuals.iter().find(|v| v.content.title == "Extraction plan").unwrap().revision, 2);
    // Undo reverts what was applied: the cards, not the refused visual.
    pipeline::undo(&services, &stale.id).unwrap();
    assert_eq!(services.db.read(|c| query::card::get(c, &deal)).unwrap().card.summary, "Curation owns it.");
}

const BETA: &str = "Synthetic note. The team agreed to ship the beta on Friday.";

/// The answers that file the beta decision in a new subject.
fn beta() -> Prepared {
    let operations = r#"[
        {"type":"create_subject","temp_id":"tmp_s","title":"Beta","description":""},
        {"type":"create_zone","temp_id":"tmp_z","subject_id":"tmp_s","title":"Release","description":""},
        {"type":"create_card","temp_id":"tmp_c","primary_zone_id":"tmp_z","content":{"card_type":"decision",
          "title":"Ship on Friday","summary":"The beta ships on Friday.","rationale":null,"epistemic_status":"agreed",
          "lifecycle_status":"active","effective_date":null,"action":null,
          "claims":[{"text":"The beta ships on Friday.","epistemic_status":"agreed","evidence_ids":["ev_1"]}]}}]"#;
    let evidence = format!("[{}]", quote("ev_1", "The team agreed to ship the beta on Friday."));
    let units = r#"[{"id":"k1","description":"The beta ships on Friday (agreed).","evidence_ids":["ev_1"]}]"#;
    let coverage = r#"[{"knowledge_id":"k1","disposition":"created","target_ids":["tmp_c"],"reason":null}]"#;
    answers(&evidence, units, operations, coverage)
}

/// Each step is reported as it starts and as it ends, and recorded with the
/// run. Visuals are asked only about the zones whose cards changed.
#[test]
fn steps_are_reported_as_they_happen() {
    let services = empty();
    let seen = RefCell::new(Vec::<StepReport>::new());
    let visual = r#"[{"temp_id":"tmp_v","visual_id":null,"expected_revision":null,"reason":"First overview.",
        "visual":{"title":"Beta release","scope":"zone","owner_id":"tmp_z","type":"timeline","state":"planned",
          "conceptual":false,"knowledge_refs":["tmp_c"],"nodes":[],"edges":[],"groups":[],
          "data":[{"label":"Ship","value":null,"unit":null,"series":null,"date":null,"text":"Friday","knowledge_refs":["tmp_c"]}]}}]"#;
    let answers = Prepared { visuals: Some(drawing(visual)), ..beta() };
    let outcome = pipeline::capture_reporting(
        &provided(&services, BETA, answers),
        CaptureInput { text: BETA.into(), ..Default::default() },
        &|step| seen.borrow_mut().push(step.clone()),
    )
    .unwrap();
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    let seen = seen.into_inner();
    let order: Vec<_> = seen.iter().map(|step| (step.step, step.status)).collect();
    use PipelineStep::*;
    use StepStatus::*;
    assert_eq!(
        order,
        [
            (Extraction, Running),
            (Extraction, Done),
            (Integration, Running),
            (Integration, Done),
            (Visuals, Running),
            (Visuals, Done)
        ]
    );
    let ended: Vec<&StepReport> = seen.iter().filter(|step| step.status != Running).collect();
    assert_eq!(run.steps.iter().collect::<Vec<_>>(), ended, "what was shown is what was recorded");
    assert_eq!(run.steps.iter().map(|step| step.count).collect::<Vec<_>>(), [Some(1), Some(1), Some(1)]);
    assert_eq!((run.summary.cards_created, run.summary.visuals_created), (1, 1));
}

/// A visuals answer that cannot be used fails its step, never the run: the
/// cards are the knowledge, and the earlier steps were paid for.
#[test]
fn a_failed_visuals_step_keeps_the_cards() {
    let services = empty();
    let answers = Prepared { visuals: Some("not json"), ..beta() };
    let run = run_of(&capture(&services, BETA, answers)).clone();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    assert_eq!(run.error, None);
    assert_eq!(run.steps[2].status, StepStatus::Failed);
    assert!(run.steps[2].error.as_deref().unwrap().contains("does not follow the contract"), "{:?}", run.steps[2]);
    assert_eq!(run.summary.cards_created, 1);
    card_id(&services, "Ship on Friday");
    assert_eq!(count(&services, "SELECT COUNT(*) FROM visuals"), 0);
}

/// Testing only: erasing removes every capture and all knowledge, from the
/// tables and from the files, keeps settings, and leaves a working app.
#[test]
fn erasing_everything_starts_from_scratch() {
    let dir = std::env::temp_dir().join(format!("vestige-erase-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("vestige.db");
    let services = Services::new(Db::open(&file).unwrap(), Arc::new(Disabled));
    fixtures::load_samples(&services).unwrap();
    let provider = r#"{"kind":"openai","model":"gpt-test"}"#;
    services.db.write(|tx| app_state::set(tx, app_state::PROVIDER, provider)).unwrap();
    let somewhere = Location { subject_id: Some("s".into()), ..Default::default() };
    services.db.write(|tx| query::navigation::save(tx, &somewhere)).unwrap();

    pipeline::erase_everything(&services).unwrap();
    assert!(footprint(&services).iter().all(|&n| n == 0), "{:?}", footprint(&services));
    for table in ["sources", "integration_runs", "search_index"] {
        assert_eq!(count(&services, &format!("SELECT COUNT(*) FROM {table}")), 0, "{table}");
    }
    assert_eq!(services.db.read(|c| app_state::get(c, app_state::PROVIDER)).unwrap().as_deref(), Some(provider));
    assert_eq!(services.db.read(|c| app_state::get(c, app_state::LAST_LOCATION)).unwrap(), None);
    // Nothing erased is left to read in the files.
    for name in ["vestige.db", "vestige.db-wal"] {
        let bytes = std::fs::read(dir.join(name)).unwrap_or_default();
        assert!(!bytes.windows(12).any(|w| w == b"Deal Service"), "{name} still holds erased text");
    }

    // The map can be built again from scratch.
    let again = fixtures::load_samples(&services).unwrap();
    assert!(again.iter().all(|outcome| !outcome.duplicate));
    assert_eq!(services.db.read(query::map::get).unwrap().subjects.len(), 4);
    drop(services);
    std::fs::remove_dir_all(&dir).ok();
}

/// A14: the latest run can be undone; an older one cannot.
#[test]
fn undo_reverts_only_the_latest_run() {
    let (services, outcomes) = loaded();
    let latest = pipeline::latest_undoable(&services).unwrap().unwrap();
    assert_eq!(latest.id, run_of(outcomes.last().unwrap()).id);

    let older = run_of(&outcomes[0]).id.clone();
    assert!(matches!(pipeline::undo(&services, &older), Err(AppError::Conflict(_))));

    let versions = count(&services, "SELECT COUNT(*) FROM card_versions");
    assert_eq!(pipeline::undo(&services, &latest.id).unwrap().status, RunStatus::Undone);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM card_versions"), versions - 6);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM evidence WHERE timestamp_label IS NOT NULL"), 0);
    let owner = card_id(&services, "Curation owns the Deal Service");
    assert_eq!(services.db.read(|c| query::card::get(c, &owner)).unwrap().card.revision, 1);

    // Undoing Now / Next / Later removes the subject, its links and its visuals.
    let nnl = run_of(&outcomes[3]).id.clone();
    pipeline::undo(&services, &nnl).unwrap();
    let map = services.db.read(query::map::get).unwrap();
    assert_eq!(map.subjects.len(), 3);
    assert!(map.links.is_empty());
    assert_eq!(count(&services, "SELECT COUNT(*) FROM search_index WHERE title = 'Epic lifecycle'"), 0);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM visuals"), 7);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM visual_versions"), 7);
}

const UNPLACED: &str = "Someone said the pilot starts on Monday and Robin runs it.";
const PLACED: &str = "Roadmap pilot: the Now / Next / Later pilot starts on Monday and Robin runs it.";

/// Knowledge filed in Unclassified, an ordinary zone, moves to its proper
/// zone once a later capture gives it context; undo puts it back.
#[test]
fn reclassified_cards_move_and_undo_puts_them_back() {
    let services = empty();
    let card = |temp_id: &str, title: &str, claim: &str, evidence: &str| {
        format!(
            r#"{{"type":"create_card","temp_id":"{temp_id}","primary_zone_id":"tmp_z","content":{{"card_type":"fact",
              "title":"{title}","summary":"{claim}","rationale":null,"epistemic_status":"reported",
              "lifecycle_status":"active","effective_date":null,"action":null,
              "claims":[{{"text":"{claim}","epistemic_status":"reported","evidence_ids":["{evidence}"]}}]}}}}"#
        )
    };
    let operations = format!(
        r#"[{{"type":"create_subject","temp_id":"tmp_s","title":"Unclassified","description":""}},
            {{"type":"create_zone","temp_id":"tmp_z","subject_id":"tmp_s","title":"Unclassified","description":""}},
            {},{}]"#,
        card("tmp_c1", "Pilot start", "The pilot starts on Monday.", "ev_1"),
        card("tmp_c2", "Pilot lead", "Robin runs the pilot.", "ev_2"),
    );
    let evidence = format!("[{},{}]", quote("ev_1", "the pilot starts on Monday"), quote("ev_2", "Robin runs it"));
    let filed = run_of(&capture(&services, UNPLACED, proposal(&evidence, &operations))).clone();
    assert_eq!(filed.status, RunStatus::Completed, "{:?}", filed.error);
    let unclassified = zone_id(&services, "Unclassified", "Unclassified");
    let (start, lead) = (card_id(&services, "Pilot start"), card_id(&services, "Pilot lead"));
    let primary = |card: &str| -> (String, i64) {
        services
            .db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT zone_id, layout_slot FROM memberships WHERE card_id = ?1 AND is_primary = 1",
                    params![card],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?)
            })
            .unwrap()
    };
    let places_before = (primary(&start), primary(&lead));
    let before = footprint(&services);

    // One card moves to a new zone; the other was already shown there.
    let moves = r#"[{"type":"create_subject","temp_id":"tmp_s","title":"Roadmap","description":""},
        {"type":"create_zone","temp_id":"tmp_z","subject_id":"tmp_s","title":"Pilot","description":""},
        {"type":"move_card","card_id":"{{card:Pilot start}}","zone_id":"tmp_z","reason":"The pilot is the roadmap pilot."},
        {"type":"add_membership","card_id":"{{card:Pilot lead}}","zone_id":"tmp_z","reason":"Same pilot."},
        {"type":"move_card","card_id":"{{card:Pilot lead}}","zone_id":"tmp_z","reason":"The pilot is the roadmap pilot."},
        {"type":"move_card","card_id":"{{card:Pilot lead}}","zone_id":"tmp_z","reason":"Already there: nothing to do."}]"#;
    let moved = run_of(&capture(&services, PLACED, proposal("[]", moves))).clone();
    assert_eq!(moved.status, RunStatus::Completed, "{:?}", moved.error);
    assert_eq!(moved.summary.cards_moved, 2);
    let pilot = zone_id(&services, "Roadmap", "Pilot");
    assert_eq!(primary(&start).0, pilot);
    assert_eq!(primary(&lead).0, pilot);
    assert_eq!(count(&services, &format!("SELECT COUNT(*) FROM memberships WHERE zone_id = '{unclassified}'")), 0);
    assert_eq!(count(&services, &format!("SELECT COUNT(*) FROM memberships WHERE card_id = '{lead}'")), 1);
    // The same cards: ids, revisions and evidence are kept.
    assert_eq!((card_id(&services, "Pilot start"), card_id(&services, "Pilot lead")), (start.clone(), lead.clone()));
    assert_eq!(services.db.read(|c| query::card::get(c, &start)).unwrap().card.revision, 1);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM evidence"), 2);

    pipeline::undo(&services, &moved.id).unwrap();
    assert_eq!((primary(&start), primary(&lead)), places_before);
    assert_eq!(footprint(&services), before);
}

/// A15: without a provider the run fails, the source is kept, and a retry
/// with a working provider completes.
#[test]
fn missing_provider_keeps_the_source_for_retry() {
    let services = empty();
    let outcome = pipeline::capture(&services, CaptureInput { text: BETA.into(), ..Default::default() }).unwrap();
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.is_some());
    assert_eq!(statuses(run), [(PipelineStep::Extraction, StepStatus::Failed)]);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM sources"), 1);

    let working = provided(&services, BETA, beta());
    let retried = pipeline::retry(&working, &run.id).unwrap();
    assert_eq!(retried.status, RunStatus::Completed, "{:?}", retried.error);
    assert_eq!(retried.summary.cards_created, 1);
    assert_eq!(retried.coverage.created, 1);
    assert!(matches!(pipeline::retry(&working, &retried.id), Err(AppError::Conflict(_))));
}

/// The provider is told only about the cards a capture restates or names:
/// everything sent is billed. A capture on another topic sends no card, even
/// when it shares common words with the map.
#[test]
fn context_holds_only_the_cards_a_capture_restates() {
    let (services, _) = loaded();
    let context = |text: &str| services.db.read(|c| context::build(c, text)).unwrap();

    let elsewhere = context(
        "Quarterly offsite planning. The team will review the travel budget, plan the agenda and list the deals \
         each sales team wants to discuss. Success criteria: everyone attends and the plan is shared.",
    );
    assert!(elsewhere.cards.is_empty(), "{:?}", elsewhere.cards.iter().map(|c| &c.content.title).collect::<Vec<_>>());
    assert!(elsewhere.evidence.is_empty() && elsewhere.relations.is_empty());
    assert_eq!(elsewhere.subjects.len(), 4, "the subject directory is always sent");

    let followup = context(
        "Deal Service follow-up. The preliminary estimate of the extraction is still about three quarters; it is \
         not a commitment.",
    );
    let titles: BTreeSet<&str> = followup.cards.iter().map(|c| c.content.title.as_str()).collect();
    assert!(titles.contains("Preliminary extraction estimate"), "{titles:?}");
    assert!(titles.len() <= 6, "{titles:?}");
}

/// A18: search finds cards across subjects, with their place.
#[test]
fn search_finds_cards_with_their_place() {
    let (services, _) = loaded();
    let hits = services.db.read(|c| query::search::run(c, "hyperlink")).unwrap();
    let hit = hits.iter().find(|h| h.title == "Final hyperlink color").expect("found by title");
    assert_eq!(hit.kind, "card");
    assert_eq!(hit.subject_title, "PrimeNG and Design System");
    assert!(hit.zone_title.is_some());

    // Found through the text of a claim.
    let hits = services.db.read(|c| query::search::run(c, "215")).unwrap();
    assert!(hits.iter().any(|h| h.title == "Maximum possible expertise score"));
    assert!(services.db.read(|c| query::search::run(c, "\" OR 1=1 --")).is_ok());
}

#[test]
fn navigation_restores_what_still_exists() {
    let (services, _) = loaded();
    let card = card_id(&services, "Maximum possible expertise score");
    let zone = zone_id(&services, "CPF Fullstack", "Calibration");
    let subject = services.db.read(|c| query::zone::get(c, &zone)).unwrap().subject.id;
    let full = Location { subject_id: Some(subject.clone()), zone_id: Some(zone), card_id: Some(card) };
    services.db.write(|tx| query::navigation::save(tx, &full)).unwrap();
    assert_eq!(services.db.read(query::navigation::restore).unwrap(), full);

    let stale = Location { zone_id: Some("gone".into()), ..full.clone() };
    services.db.write(|tx| query::navigation::save(tx, &stale)).unwrap();
    let restored = services.db.read(query::navigation::restore).unwrap();
    assert_eq!(restored, Location { subject_id: Some(subject), ..Default::default() });
}

#[test]
fn card_types_cover_the_sample_map() {
    let (services, _) = loaded();
    for card_type in
        [CardType::Fact, CardType::Decision, CardType::Question, CardType::Action, CardType::Mechanism, CardType::Risk]
    {
        let n: i64 = services
            .db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM cards WHERE type = ?1", params![card_type], |r| r.get(0))?))
            .unwrap();
        assert!(n > 0, "{card_type:?}");
    }
}
