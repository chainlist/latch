# Decisions and divergences

Where the implementation adds to, interprets or departs from the
[product specification](product-spec.md), and why. Section numbers refer to the specification.
Add an entry whenever a change diverges from it (section 11).

## Stack

- **Tauri 2, SvelteKit 3, Svelte 5, Rust, SQLite (bundled, WAL, FTS5)**, as recommended in
  section 7. The frontend is a static single-page app (`adapter-static`, no server rendering):
  Tauri serves the build, and every `load` runs in the webview.
- **No component library, no state library.** The interface is small and specific; plain Svelte
  components and CSS tokens keep it light and readable. Icons come from Lucide, one module per
  icon, and the font (Inter) is bundled so nothing is fetched at run time.

## Schema (section 4.4)

The tables follow the minimum contract. Additions:

- **`subjects.overview_card_id`**: the mechanism card whose diagram is the subject's overview at
  level 2. The overview is a real card with evidence, not a free-floating diagram, so it stays
  versioned and sourced like everything else.
- **`card_versions.reason` and `card_versions.run_id`**: section 6.4 asks every update for a
  concise reason; storing it shows "why it changed" in the history. `run_id` ties a revision to
  the integration that created it, which undo needs.
- **`evidence.supports`**: the key of the alternative an excerpt supports, for disputed and open
  cards. The card panel shows each position with its own excerpts (section 6.3, PrimeNG example).
- **`integration_runs.changes_json` and `summary_json`**: the list of reversible effects of a run
  (for undo) and its change counts (for the capture result). `operations_json` keeps the
  proposal as received, for audit.
- **`integration_runs.status` adds `undone`**, so an undone run stays in the audit log.
- **`app_state`**: a key/value table for UI state that must survive a restart (the last
  location).
- **`search_index`**: an FTS5 table over current titles, summaries and texts of subjects, zones
  and cards, maintained on every write.
- **Lifecycle of a revision.** Revisions are immutable, so a revision's `lifecycle_status` is the
  card's lifecycle when it was written. A revision that is no longer current is shown as
  superseded (section 6.2 rule 7: "historical/superseded") without rewriting it.
- **Offsets** are UTF-8 byte offsets into `sources.raw_text`, end exclusive.

## Integration (section 6)

- **Source identity.** A capture's identity is a SHA-256 of its text, ignoring line endings and
  surrounding blank space. An identical capture is a no-op that reports the earlier run (test
  A04). Any other difference makes a new source variant, kept in full (section 6.2 rule 1).
  `external_id` and `source_url` are stored as inert metadata; matching on them is not used yet.
- **Reuse before create.** `create_subject` and `create_zone` reuse an existing subject or zone
  with the same normalized title instead of creating a duplicate. `create_card` reuses a card of
  the same type in the same zone whose normalized title and summary match, and only adds the new
  evidence. This is the application-side recheck of section 6.1; semantic matching stays the
  provider's job.
- **Update dispositions** are explicit (`enrich`, `supersede`, `dispute`), as section 6.4 asks.
  A `supersede` must carry an agreed or reported status, so a mere proposal can never replace a
  decision (test A09). A `dispute` must be disputed or unresolved. An update that restates the
  current content adds evidence without a new revision. Stale `expectedRevision` values are
  rejected.
- **The provider cannot set lifecycle status.** New revisions are always active; supersession is
  expressed by the disposition and the revision chain, never by the model archiving things
  (section 6.2 rule 10: no automatic archive).
- **`set_subject_overview`** is an extra operation that names the mechanism card shown as a
  subject's overview.
- **Candidate context.** All subjects and zones, plus up to `CONTEXT_CARDS_MAX` (40) cards found
  by FTS5 over up to `CONTEXT_KEYWORDS_MAX` (128) distinct words of the capture. FTS5 ranks by
  rarity, so a generous keyword list lets one distinctive word find its card.
- **Quote resolution** accepts exact matches first, then tolerates differences in white space,
  typographic quotes and dashes. The stored excerpt is always the source's own text.
- **Undo is limited to the latest completed run.** Later runs may build on earlier ones, and
  section 7 says to reject unsafe rollback; refusing anything but the latest is the simplest safe
  rule. The source and the run's audit record are kept; the run is marked `undone` (test A14).
- **No provider is configured.** Section 12 leaves the choice open, and section 7 forbids
  transmitting source data by default. The `Disabled` provider stores the capture and records a
  retryable failed run (test A15). Adding a real provider means implementing the `Provider` trait.

## Sample map (milestone M0)

- The four subjects and 26 zones of the reference are built from **synthetic** captures with
  prepared proposals, run through the real pipeline by a fixture provider. They are clearly
  labeled as synthetic and are not real meeting content.
- The contextual link between Now / Next / Later and Deal Service is **inferred** and drawn
  dashed, as section 6.3 describes it as contextual rather than a dependency.

## Interface (section 5)

- **Semantic zoom is click-to-focus**, with View Transitions to keep the sense of zooming in and
  out (shared element names for subjects and zones). Continuous geometric zoom is an open
  decision (section 12).
- **Level 4 is a side panel** on the zone page (`?card=<id>`), which section 5.4 allows. It keeps
  the zone visible behind the card.
- **`/cards/[cardId]`** resolves a card to its primary place and redirects there. Diagram nodes
  that point at cards outside the current zone use it, so a diagram never needs to know where a
  card lives.
- **Diagrams** are drawn from validated data with a small deterministic layered layout (no graph
  library): stable positions for the same input, cycles drawn around the side, inferred nodes and
  edges dashed (test A17).
- **The last location is restored once, at launch.** Every navigation saves it.

## Not built yet

From the specification, deliberately left for later milestones: a real extraction provider and
its settings (M2), user corrections and source removal, export, and the M3 pilot features.
