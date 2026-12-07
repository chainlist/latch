//! Acceptance tests of the product specification (section 9), run through
//! the real pipeline on an in-memory database with the sample map loaded.

use std::sync::Arc;

use rusqlite::{params, OptionalExtension};
use vestige_lib::db::Db;
use vestige_lib::domain::{CardType, EpistemicStatus, RunStatus};
use vestige_lib::error::AppError;
use vestige_lib::fixtures::{self, SAMPLES};
use vestige_lib::integration::pipeline::{self, CaptureInput, CaptureOutcome, RunView};
use vestige_lib::provider::fixture::FixtureProvider;
use vestige_lib::provider::Disabled;
use vestige_lib::query::{self, navigation::Location};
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
    ["subjects", "zones", "cards", "card_versions", "memberships", "evidence", "relations", "subject_relations"]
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

/// Captures a text with a prepared proposal (placeholders allowed).
fn capture(services: &Services, text: &'static str, proposal: &'static str) -> CaptureOutcome {
    let services = services.with_provider(Arc::new(FixtureProvider::new([(text, proposal)])));
    pipeline::capture(&services, CaptureInput { text: text.into(), ..Default::default() }).unwrap()
}

#[test]
fn sample_map_loads_four_subjects() {
    let (services, outcomes) = loaded();
    assert_eq!(outcomes.len(), SAMPLES.len());
    for outcome in &outcomes {
        let run = run_of(outcome);
        assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
        assert!(!run.summary.subject_ids.is_empty());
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
fn overview_diagrams_point_to_real_cards() {
    let (services, _) = loaded();
    let map = services.db.read(query::map::get).unwrap();
    let mut overviews = 0;
    for tile in &map.subjects {
        let view = services.db.read(|c| query::subject::get(c, &tile.subject.id)).unwrap();
        let Some(overview) = view.overview else { continue };
        overviews += 1;
        for reference in overview.diagram.nodes.iter().filter_map(|n| n.card_ref.as_deref()) {
            services.db.read(|c| query::card::get(c, reference)).expect("diagram refs resolve to cards");
        }
    }
    assert_eq!(overviews, 3, "CPF, Deal Service and Now / Next / Later have an overview");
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
    let summary = &run_of(outcomes.last().unwrap()).summary;
    assert_eq!((summary.subjects_created, summary.zones_created), (0, 0));
    assert_eq!((summary.cards_created, summary.cards_updated), (0, 0));
    assert_eq!(summary.evidence_added, 6);
    let owner = card_id(&services, "Curation owns the Deal Service");
    let detail = services.db.read(|c| query::card::get(c, &owner)).unwrap();
    assert_eq!(detail.card.revision, 1);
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
    assert_eq!(detail.card.payload.value.as_deref(), Some("215"));
    assert_eq!(detail.also_in.len(), 1);

    let highest = card_id(&services, "Highest observed score");
    let detail = services.db.read(|c| query::card::get(c, &highest)).unwrap();
    assert_eq!(detail.card.payload.value.as_deref(), Some("unknown"));
}

/// A07: contradictory statements stay a dispute, with both sides sourced.
#[test]
fn hyperlink_color_is_disputed() {
    let (services, _) = loaded();
    let id = card_id(&services, "Final hyperlink color");
    let detail = services.db.read(|c| query::card::get(c, &id)).unwrap();
    assert_eq!(detail.card.epistemic_status, EpistemicStatus::Disputed);
    assert!(detail.card.payload.alternatives.len() >= 2);
    let supported: std::collections::BTreeSet<_> = detail.evidence.iter().filter_map(|e| e.supports.clone()).collect();
    assert!(supported.len() >= 2, "each alternative keeps its own evidence");
}

const SUPERSEDE_TEXT: &str = "Deal Service follow-up. Both teams agreed that the domain list moves to the \
     Deal Service in the first step after all, because the RTB core team cannot maintain it.";

/// A08: an explicit, agreed change creates revision 2 and keeps revision 1.
#[test]
fn supersede_creates_a_new_revision() {
    let (services, _) = loaded();
    let outcome = capture(
        &services,
        SUPERSEDE_TEXT,
        r#"{"schemaVersion":1,"operations":[{"op":"update_card",
            "cardRef":"{{card:Domain list stays in RTB core initially}}",
            "expectedRevision":{{rev:Domain list stays in RTB core initially}},
            "disposition":"supersede","reason":"Both teams agreed to move the domain list.",
            "title":"Domain list moves to the Deal Service","summary":"The domain list moves to the Deal Service in the first step.",
            "epistemicStatus":"agreed",
            "evidence":[{"quote":"Both teams agreed that the domain list moves to the Deal Service in the first step after all"}]}]}"#,
    );
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.error);
    assert_eq!(run.summary.cards_updated, 1);
    let id = card_id(&services, "Domain list moves to the Deal Service");
    let history = services.db.read(|c| query::card::history(c, &id)).unwrap();
    assert_eq!(history.len(), 2);
    let current = history.iter().find(|v| v.is_current).unwrap();
    assert_eq!(current.revision, 2);
    assert!(current.reason.is_some());
    assert!(current.evidence_count >= 2, "evidence of revision 1 is carried forward");
    assert!(history.iter().any(|v| v.revision == 1 && v.title == "Domain list stays in RTB core initially"));
}

/// A09: a proposal is not a decision: it cannot supersede one.
#[test]
fn proposed_change_cannot_supersede() {
    let (services, _) = loaded();
    let before = footprint(&services);
    let outcome = capture(
        &services,
        SUPERSEDE_TEXT,
        r#"{"schemaVersion":1,"operations":[{"op":"update_card",
            "cardRef":"{{card:Domain list stays in RTB core initially}}","expectedRevision":1,
            "disposition":"supersede","reason":"Suggested move.",
            "title":"Domain list moves to the Deal Service","summary":"The domain list moves to the Deal Service.",
            "epistemicStatus":"proposed",
            "evidence":[{"quote":"the domain list moves to the Deal Service in the first step"}]}]}"#,
    );
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.as_deref().unwrap().contains("supersession"));
    assert_eq!(footprint(&services), before);
}

/// A11: one bad operation rejects the whole proposal, leaving no trace.
#[test]
fn invalid_proposal_leaves_no_trace() {
    let (services, _) = loaded();
    let before = footprint(&services);
    let outcome = capture(
        &services,
        "A brand new topic about release trains. Trains leave every two weeks.",
        r#"{"schemaVersion":1,"operations":[
            {"op":"create_subject","tempId":"s","title":"Release trains"},
            {"op":"create_zone","tempId":"z","subjectRef":"s","title":"Cadence"},
            {"op":"create_card","tempId":"c","zoneRef":"z","type":"fact","title":"Cadence","summary":"Every two weeks.",
             "epistemicStatus":"reported","evidence":[{"quote":"Trains leave every two weeks."}]},
            {"op":"create_card","tempId":"d","zoneRef":"z","type":"fact","title":"Invented","summary":"Not in the text.",
             "epistemicStatus":"reported","evidence":[{"quote":"Trains are cancelled in August."}]}]}"#,
    );
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.as_deref().unwrap().starts_with("Operation 4 (create_card)"));
    assert_eq!(footprint(&services), before);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM search_index WHERE title = 'Release trains'"), 0);
}

/// A14: the latest run can be undone; an older one cannot.
#[test]
fn undo_reverts_only_the_latest_run() {
    let (services, outcomes) = loaded();
    let latest = pipeline::latest_undoable(&services).unwrap().unwrap();
    assert_eq!(latest.id, run_of(outcomes.last().unwrap()).id);

    let older = run_of(&outcomes[0]).id.clone();
    assert!(matches!(pipeline::undo(&services, &older), Err(AppError::Conflict(_))));

    let evidence = count(&services, "SELECT COUNT(*) FROM evidence");
    assert_eq!(pipeline::undo(&services, &latest.id).unwrap().status, RunStatus::Undone);
    assert_eq!(count(&services, "SELECT COUNT(*) FROM evidence"), evidence - 6);

    // Undoing Now / Next / Later removes the subject and its links.
    let nnl = run_of(&outcomes[3]).id.clone();
    pipeline::undo(&services, &nnl).unwrap();
    let map = services.db.read(query::map::get).unwrap();
    assert_eq!(map.subjects.len(), 3);
    assert!(map.links.is_empty());
    assert_eq!(count(&services, "SELECT COUNT(*) FROM search_index WHERE title = 'Epic lifecycle'"), 0);
}

/// A15: without a provider the run fails, the source is kept, and a retry
/// with a working provider completes.
#[test]
fn missing_provider_keeps_the_source_for_retry() {
    let services = empty();
    let text = "Synthetic note. The team agreed to ship the beta on Friday.";
    let outcome = pipeline::capture(&services, CaptureInput { text: text.into(), ..Default::default() }).unwrap();
    let run = run_of(&outcome);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.error.is_some());
    assert_eq!(count(&services, "SELECT COUNT(*) FROM sources"), 1);

    let working = services.with_provider(Arc::new(FixtureProvider::new([(
        text,
        r#"{"schemaVersion":1,"operations":[
            {"op":"create_subject","tempId":"s","title":"Beta"},
            {"op":"create_zone","tempId":"z","subjectRef":"s","title":"Release"},
            {"op":"create_card","tempId":"c","zoneRef":"z","type":"decision","title":"Ship on Friday",
             "summary":"The beta ships on Friday.","epistemicStatus":"agreed",
             "evidence":[{"quote":"The team agreed to ship the beta on Friday."}]}]}"#,
    )])));
    let retried = pipeline::retry(&working, &run.id).unwrap();
    assert_eq!(retried.status, RunStatus::Completed, "{:?}", retried.error);
    assert_eq!(retried.summary.cards_created, 1);
    assert!(matches!(pipeline::retry(&working, &retried.id), Err(AppError::Conflict(_))));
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
