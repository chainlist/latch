//! Size bounds. Everything the model or the user sends is bounded so a bad
//! proposal cannot bloat the database or the screen. The model is told these
//! bounds with every request (`provider::prompt`).

/// Characters, counted as Unicode scalar values.
pub const TITLE_MAX: usize = 120;
pub const SUMMARY_MAX: usize = 600;
pub const DESCRIPTION_MAX: usize = 240;
pub const TEXT_MAX: usize = 600;
pub const LABEL_MAX: usize = 60;
pub const REASON_MAX: usize = 300;
pub const URL_MAX: usize = 2048;
/// Temporary ids a proposal gives the things it creates, and visual node ids.
pub const ID_MAX: usize = 64;

pub const QUOTE_MIN: usize = 6;
pub const QUOTE_MAX: usize = 1200;
/// New excerpts declared by one proposal.
pub const EVIDENCE_MAX: usize = 600;
pub const CLAIMS_MAX: usize = 12;
/// Excerpts one claim cites; support accumulates as sources restate it.
pub const EVIDENCE_PER_CLAIM_MAX: usize = 40;
pub const ASSIGNEES_MAX: usize = 8;

pub const OPERATIONS_MAX: usize = 400;
pub const COVERAGE_MAX: usize = 400;
pub const WARNINGS_MAX: usize = 50;
/// Ids one coverage entry or one warning points to.
pub const TARGETS_MAX: usize = 24;
/// Bytes of raw capture text.
pub const RAW_TEXT_MAX: usize = 2_000_000;

pub const VISUAL_NODES_MAX: usize = 30;
pub const VISUAL_EDGES_MAX: usize = 60;
pub const VISUAL_GROUPS_MAX: usize = 10;
pub const VISUAL_DATA_MAX: usize = 40;
/// Cards one visual, or one of its elements, may refer to.
pub const VISUAL_REFS_MAX: usize = 60;

/// Spatial stability (spec 5.6): bounded previews, growth goes one level down.
pub const MAP_VISIBLE_ZONES: usize = 8;
pub const ZONE_PREVIEW_LABELS: i64 = 3;

pub const SEARCH_RESULTS_MAX: i64 = 30;
/// Existing cards offered to the extraction provider as merge candidates, at
/// most: only cards the capture clearly restates are offered (below), and
/// every one is billed by a paid provider. A rerun of a long meeting
/// restates about twenty.
pub const CONTEXT_CARDS_MAX: usize = 24;
/// A card is a candidate when the capture contains at least this many of its
/// meaningful words...
pub const CONTEXT_MATCH_WORDS: usize = 3;
/// ...carrying at least this share of the card's words, each weighted by its
/// rarity among the cards. Measured on the sample map: cards a capture
/// restates score 0.55 and up. A card it merely brushes rarely gets in, and
/// costs little when it does.
pub const CONTEXT_MATCH_SHARE: f64 = 0.4;
/// Existing visuals offered to the visuals step (of the changed zones, their
/// subjects and their cards).
pub const CONTEXT_VISUALS_MAX: usize = 12;
/// Zones whose cards changed that the visuals step draws for, first touched
/// first. A capture that changes more is a large import; the rest keep
/// their visuals until a later capture touches them.
pub const VISUAL_CONTEXT_ZONES_MAX: usize = 8;
/// Cards of those zones sent to the visuals step, in zone order.
pub const VISUAL_CONTEXT_CARDS_MAX: usize = 60;
/// Characters of an existing excerpt shown to the model: enough to recognize
/// it, since the model cites it by id and never copies it.
pub const CONTEXT_QUOTE_MAX: usize = 280;
