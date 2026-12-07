//! Size bounds. Everything the model or the user sends is bounded so a bad
//! proposal cannot bloat the database or the screen.

/// Characters, counted as Unicode scalar values.
pub const TITLE_MAX: usize = 120;
pub const SUMMARY_MAX: usize = 600;
pub const DESCRIPTION_MAX: usize = 240;
pub const TEXT_MAX: usize = 600;
pub const LABEL_MAX: usize = 60;
pub const REASON_MAX: usize = 300;
pub const URL_MAX: usize = 2048;

pub const QUOTE_MIN: usize = 6;
pub const QUOTE_MAX: usize = 1200;
pub const EVIDENCE_PER_OPERATION_MAX: usize = 12;
pub const ALTERNATIVES_MAX: usize = 6;

pub const OPERATIONS_MAX: usize = 400;
/// Bytes of raw capture text.
pub const RAW_TEXT_MAX: usize = 2_000_000;

pub const DIAGRAM_NODES_MAX: usize = 24;
pub const DIAGRAM_EDGES_MAX: usize = 40;
pub const DIAGRAM_COLUMNS_MAX: usize = 6;
pub const DIAGRAM_ROWS_MAX: usize = 12;
pub const DIAGRAM_METRICS_MAX: usize = 8;
pub const DIAGRAM_EVENTS_MAX: usize = 12;

/// Spatial stability (spec 5.6): bounded previews, growth goes one level down.
pub const MAP_VISIBLE_ZONES: usize = 8;
pub const ZONE_PREVIEW_LABELS: i64 = 3;

pub const SEARCH_RESULTS_MAX: i64 = 30;
/// Existing cards offered to the extraction provider as merge candidates.
pub const CONTEXT_CARDS_MAX: i64 = 40;
/// Distinct words of a capture used to look for those candidates. FTS5
/// ranks by rarity, so a generous list lets one distinctive word count.
pub const CONTEXT_KEYWORDS_MAX: usize = 128;
