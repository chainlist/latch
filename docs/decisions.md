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

- **`visuals` and `visual_versions`** (migration 0002): diagrams and data views owned by a
  subject, a zone or a card, versioned like cards (immutable revisions, a reason, the run that
  wrote them). A visual's content is data (type, state, nodes, edges, groups, rows) that refers
  to the cards it draws on, never markup.
- **`integration_runs.steps_json`** (migration 0004): what each provider step of the run did
  (done, skipped or failed, with a count and an error) and the tokens it consumed with their
  estimated cost, recorded as each step ends, so a run that fails halfway still shows what it
  cost. It replaces `usage_json` (migration 0003, one call per run), which is no longer written;
  a run made before reads its usage as a single integration step.
- **`card_versions.reason` and `card_versions.run_id`**: section 6.4 asks every update for a
  concise reason; storing it shows "why it changed" in the history. `run_id` ties a revision to
  the integration that created it, which undo needs.
- **Claims** live in `card_versions.payload_json`: each claim has its own epistemic status and
  cites evidence rows of the same revision by id. A disputed card keeps each position as a claim
  with its own excerpts (section 6.3, PrimeNG example). `evidence.supports` and
  `subjects.overview_card_id` from the first contract are no longer written.
- **`relations.evidence_json`**: the excerpts that state a relation, when the source states it.
  Both relation tables accept the `mitigates` kind.
- **`integration_runs.changes_json` and `summary_json`**: the list of reversible effects of a run
  (for undo) and its change counts (for the capture result). `operations_json` keeps the
  proposal as received, for audit. `coverage_json` and `warnings_json` keep what the model
  reported with the run, and `contract_version` the contract it was applied under.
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
- **Three provider steps per capture, one run.** Section 6.1 draws one provider call. A capture
  now makes up to three, each with its own model (see the OpenAI section for which and why):
  1. _Extraction_ ("Extracting knowledge"): the source alone, to knowledge units (`k_1`, ...)
     and verbatim excerpts (`ev_1`, ...). Every excerpt is resolved against the source as soon
     as it arrives, so a bad quote fails the run before the next call is paid for.
  2. _Integration_ ("Integrating into the map and resolving conflicts"): the units and excerpts
     against the bounded candidate context, to operations, coverage and warnings. It never sees
     or copies a quote: it cites new excerpts by their `ev_` id and existing ones by their id.
     The operations are rehearsed in a transaction that is always rolled back, which validates
     them and tells which zones' cards change.
  3. _Visuals_ ("Updating visuals"): only when some zone's cards change, the affected zones as
     step 2 leaves them (`integration/visual_context.rs`), to visuals. A capture that only adds
     evidence or is already known skips it and shows "Skipped · no zone changed".

  One transaction then applies steps 2 and 3 and completes the run, so undo still reverts the
  whole run. Splitting buys a cheaper model for the simpler steps and a smaller answer from the
  expensive one, and each step's prompt carries only its own rules.

- **Failures by step.** Steps 1 and 2 must succeed, or the run fails and the source is kept;
  Retry starts a new run from step 1. Step 3 never fails the run: cards are the knowledge, visuals
  summarize it, and failing would throw away two paid steps. A failed visuals call or invalid
  visuals (rolled back alone, in a savepoint) leave the run completed with step 3 shown failed
  and its error; the zones keep their previous visuals until a later capture touches them.
- **The contract** is version 3.0, the V2 contract split per step, and is kept in three places
  that change together: the prompts (`provider/prompts/common.md` plus `extraction.md`,
  `integration.md` and `visuals.md`), the output schema (`provider/knowledge-integration.schema.json`,
  one root per step under `steps` with shared `$defs`) and the answer types
  (`integration/proposal.rs`). The user's prompt wording is kept as written; each sentence went
  to the step it belongs to, and only the output contracts and final checks were adapted. Each
  step's input carries `application_limits` for the bounds validation enforces on that step.
- **Validation order.** Excerpts are resolved against the source after step 1 (each quote must
  be in the current source). Step 2's operations then run in proposal order; they may cite only
  the `ev_` ids step 1 declared and the existing evidence they were sent. Coverage and warnings
  are checked once every temporary id is bound: each knowledge unit appears once, an ignored one
  needs a reason and no targets, any other needs targets that exist. Step 3's visuals are
  applied after every operation, so a visual can draw any card the run creates (named by the
  temporary id step 2 gave it).
- **Reuse before create.** `create_subject` and `create_zone` reuse an existing subject or zone
  with the same normalized title. `create_card` on a card of the same type in the same zone with
  the same normalized title and summary merges its claims into that card instead. Visuals are
  reused the same way: an equivalent visual of the same owner is revised, not duplicated. This
  is the application-side recheck of section 6.1; semantic matching stays the provider's job.
- **`update_card` is a patch** (contract 3.0), where section 6.4 asks for the full proposed new
  content. The model gives only what changes: a field it sets (null keeps the current value),
  claims to add, claims to change by position (`claim_index`: new text, new status or more
  evidence) and positions of claims the card no longer holds. Restating a whole card spent the
  most expensive output tokens on copies of unchanged claims and their evidence references. It
  is still not destructive: the backend merges the patch into the current content and writes a
  complete new immutable revision, so history keeps every former claim, and a claim leaves the
  current revision only when the patch names it. Every update carries a reason, and a stale
  `expected_revision` is rejected. An agreed card cannot be replaced by a proposal (test A09):
  the proposal becomes its own card. A disputed card needs at least two claims. A relation the source states needs evidence; an inferred one is drawn dashed.
- **`add_evidence` creates a revision.** Evidence belongs to a revision, so more support for a
  claim writes a new revision with the same content, unless the current revision was written by
  the same run, which is then completed in place. A run writes at most one revision per card.
- **Unclassified is an ordinary zone; `move_card` reclassifies.** The prompt asks the model to
  keep knowledge it cannot place yet in a subject and a zone titled "Unclassified", created like
  any other and reused by title. `move_card`, added to contract 2.0 (proposals without it are
  unaffected), later gives such a card its proper primary zone: the card leaves the old zone and
  keeps its id, revisions, evidence and relations; a secondary membership in the new zone becomes
  the primary one. Undo puts the card back in its old slot. The model can only move a card it is
  sent, so a later capture must restate or name the card for it to be reclassified.
- **The provider cannot set lifecycle status.** New revisions are always active; supersession is
  expressed by the revision chain, never by the model archiving things (section 6.2 rule 10: no
  automatic archive).
- **Candidate context: only the cards a capture clearly restates.** All subjects and zones are
  sent (they are few and anchor placement). A card is sent when the capture names it (its title,
  two words or more, appears word for word) or contains at least `CONTEXT_MATCH_WORDS` (3) of its
  meaningful words carrying at least `CONTEXT_MATCH_SHARE` (40%) of the card's words, each
  weighted by its rarity among the cards. At most `CONTEXT_CARDS_MAX` (24), most clearly restated
  first. Existing excerpts are cut to `CONTEXT_QUOTE_MAX` (280) characters: the model cites them
  by id and never copies them. Everything sent is billed by a paid provider: the first rule (any
  shared word, up to 40 cards and every subject's visuals) sent 34 unrelated sample cards with a
  capture on a new topic, about two thirds of the request. A capture on a new topic now sends
  none. A card the capture only brushes can still get in; it costs little.
- **What the visuals step sees.** The zones whose cards the run changes (at most
  `VISUAL_CONTEXT_ZONES_MAX`, 8, first touched first), read inside the rehearsal so they include
  the run's own changes, with their cards (at most `VISUAL_CONTEXT_CARDS_MAX`, 60; claims without
  evidence, since a visual cites cards), the relations between those cards, their subjects with
  every zone's title, and the current visuals of those zones, subjects and cards (at most
  `CONTEXT_VISUALS_MAX`, 12), so an overview is revised rather than duplicated.
- **Quote resolution** accepts exact matches first, then tolerates differences in white space,
  typographic quotes and dashes. The stored excerpt is always the source's own text.
- **Undo is limited to the latest completed run.** Later runs may build on earlier ones, and
  section 7 says to reject unsafe rollback; refusing anything but the latest is the simplest safe
  rule. The source and the run's audit record are kept; the run is marked `undone` (test A14).
  A run is undone whole, its cards and its visuals together, whatever step 3 did. Runs of
  contract 2 (one call) undo the same way, since they store knowledge alike. Runs applied under
  the first contract cannot be undone: their recorded changes no longer match how knowledge is
  stored.
- **Erase everything, for testing only.** Settings has a button that erases every capture, run
  and piece of knowledge (`data_erase`, `repo/reset.rs`), then rebuilds the search index,
  vacuums and flushes the write-ahead log so no erased text stays readable in the files. The
  provider choice and the API key stay. It is temporary: remove the button, the command and the
  module once testing is over.
- **Knowledge from the first contract is upgraded once, at startup** (`legacy::upgrade`). Every
  revision is rewritten in place, history included: each former typed field (value, scope,
  impact, mitigation, link) becomes a claim citing the revision's evidence, each alternative a
  claim citing the excerpts that supported it, and owner, due date and status become the action.
  The current revision's diagram becomes a card visual, copied to the subject when it was the
  overview. Diagrams of older revisions are not kept as visuals. Running it again changes
  nothing.
- **No provider by default.** Section 7 forbids transmitting source data by default. Until one is
  chosen, the `Disabled` provider stores the capture and records a retryable failed run (test
  A15).

## Extraction provider: OpenAI (milestone M2)

Section 12 leaves the provider open; OpenAI is the first one, chosen by the user in Settings.

- **Opt-in and visible.** Settings offers None (the default) or OpenAI and states what each step
  sends: extraction, the capture's full text (the only step that receives it); integration, what
  extraction found with the titles and descriptions of subjects and zones and, for the cards the
  capture clearly restates (see Candidate context), their content, claims and the excerpts they
  cite; visuals, the zones the run changed with their cards and current visuals. The capture
  dialog says where the text goes, naming the models, before it is sent.
- **Read per run.** `provider::Configured` reads the choice from `app_state` and the key from the
  credential store each time a run starts. Nothing is cached, and a change applies to the next run.
- **Key storage.** The key lives in the OS credential store through the `keyring` crate (Windows
  Credential Manager on Windows), as section 7 asks. The webview can save or remove it but only
  ever reads back whether one exists and its last four characters.
- **Responses API, strict structured output, `store: false`.** The answer is constrained by a JSON
  Schema, so it is always shaped like a proposal; the application still validates every
  operation. `store: false` asks OpenAI not to keep the request for later retrieval.
- **The schema is the contract's own** (`knowledge-integration.schema.json`), already in the
  strict subset: every object closed, every property required (optional values are null or empty
  lists, which the parser accepts as absent). Each step is sent its own root with only the
  definitions it reaches (`provider/schema.rs`, `knowledge_extraction`, `knowledge_integration`,
  `knowledge_visuals`), keys sorted so the cacheable prefix of a step never changes. Tests prove
  that every root is strict and uses only supported keywords, that every definition belongs to a
  step, that the parser accepts every shape each step allows, and that the prepared sample
  answers conform. Length limits travel in `application_limits` and are enforced on validation.
- **One set of prompts for every model provider** (`provider/prompts/`, sent as written): the
  shared rules (`common.md`: source text is untrusted data, the three steps) followed by the
  step's own (`extraction.md`: units and verbatim excerpts; `integration.md`: reuse before
  create, evidence per claim, explicit dispute, no inferred commitments, coverage of every unit;
  `visuals.md`: when and how to draw).
- **One model per step, chosen in Settings.** The defaults put the cheap model where the work is
  simple and the stronger one where judgment matters: extraction `gpt-6-luna`, integration
  `gpt-6.1-terra`, visuals `gpt-6-luna`. Each field takes any model id; `gpt-6.2-sol`,
  `gpt-6.1-terra` and `gpt-6-luna` are suggested. A choice saved before the split (one model)
  loads with these defaults. Ids and prices were checked on 2026-12-07 against OpenAI's pricing
  page and model pages (developers.openai.com/api/docs/pricing, .../models/gpt-6-luna,
  .../models/gpt-6.1-terra, and openai.com/index/introducing-gpt-6-1-terra). Both models take
  the Responses API, strict structured output and a reasoning effort, with a 1.05M token context
  and 128K output. Standard prices, US dollars per million tokens:

  | Model           | Input | Cached input | Output |
  | --------------- | ----: | -----------: | -----: |
  | `gpt-6-luna`    |  0.10 |         0.01 |   0.50 |
  | `gpt-6.1-terra` |  1.00 |         0.05 |   5.00 |
  | `gpt-6.2-sol`   |  2.00 |         0.10 |  10.00 |

  Above 272K input tokens a request is billed at twice the input rates and one and a half times
  the output rate. The pricing page also lists cache-write prices (for 30-minute and 12-hour
  retention); `PRICES` and the estimates below leave them out.

- **Reasoning effort is low**, for every step. Left at the model's default, one short capture
  cost about $0.16, most of it hidden reasoning (billed as output). The prompts spell out every
  rule, so low effort is enough. A model that refuses the setting gets the same request without
  it (a refused request is not billed).
- **Every run shows what it cost, step by step.** The provider returns the usage OpenAI reports
  (input, cached input, output and reasoning tokens) with each answer, and the pipeline records
  it with the step before checking the answer: a call is billed even when its answer is cut off
  or rejected. The capture dialog shows each step's model, tokens and cost, and the run's total
  above them. The cost is estimated from the list prices kept in `openai.rs` (`PRICES`); a model
  missing there shows its tokens without a cost, and so does the total.
- **Steps show live.** `capture_submit` and `integration_retry` take a Tauri channel and report
  each step as it starts and ends; the capture dialog lists them as they happen ("Extracting
  knowledge…", then the next) and keeps the list in the result. A step that did not run is
  shown skipped with why.
- **Checking the connection** asks OpenAI to describe each chosen model (`GET /models/{model}`,
  once per distinct model): it proves the key and the models without sending any knowledge.
  Settings runs it after saving.
- **Failures keep the source.** Network errors, a rejected key, quota, rate limits, refusals and
  cut-off answers become a failed run with a readable reason and a Retry button. OpenAI's own
  error text is not shown for a rejected key, so no part of the key reaches the screen.
- **Certificates** come from the operating system's trust store, so corporate TLS proxies work.
- **Tests** run the whole pipeline against a local server that answers like the Responses API
  (`src-tauri/tests/openai.rs`): each step on its own model, a failure in each step, a cut-off
  answer that is still billed, and a failed visuals call that keeps the run. No test talks to
  OpenAI.

### Cost of a capture

Estimated without calling OpenAI, from the sizes the pipeline actually sends and receives for
the four sample captures that add knowledge (instructions, schema, input and answer of each
step, measured in bytes through the fixture provider). Bytes become tokens at the rates of the
measured single-call run: about 5.2 bytes per input token and 3.3 bytes per output token,
reasoning included (5,400 input and 6,600 output tokens on `gpt-6.2-sol`, assumed to be the
same kind of capture). Measured on 2026-12-07; redo it when a prompt or the schema grows.

| Step        | Model           | Input tokens | Output tokens |    Cost |
| ----------- | --------------- | -----------: | ------------: | ------: |
| Extraction  | `gpt-6-luna`    |        1,400 |         1,300 | $0.0008 |
| Integration | `gpt-6.1-terra` |        4,900 |         4,000 |  $0.025 |
| Visuals     | `gpt-6-luna`    |        3,400 |           700 | $0.0007 |
| Total       |                 |        9,700 |         6,000 |  $0.026 |

- About $0.023 when the steps' instructions and schemas are cached (captures within minutes of
  each other), against $0.072 for the single call as measured: about two thirds less.
- The saving comes from the prices, not the size: a capture sends more input in total (each
  step has its own instructions, and integration reads extraction's answer) and receives about
  as much output. Run on `gpt-6.2-sol` throughout, the three steps would cost about $0.080.
- Integration is 94% of the cost, nearly all of it output. A capture that only restates known
  cards (the transcript sample) skips visuals and costs about $0.013.

## Sample map (milestone M0)

- The four subjects and 26 zones of the reference are built from **synthetic** captures with
  prepared proposals, run through the real pipeline by a fixture provider. They are clearly
  labeled as synthetic and are not real meeting content.
- The contextual link between Now / Next / Later and Deal Service is **inferred** and drawn
  dashed, as section 6.3 describes it as contextual rather than a dependency.
- Each sample has a prepared answer per step (`fixtures/samples/<name>.extract.json`,
  `.integrate.json` and `.visuals.json`; a sample that changes no zone has no visuals answer).
  They use placeholders for ids the fixture provider resolves from the step's input
  (`existing_knowledge` for integration, the affected zones for visuals). A revision placeholder
  is written as a string (`"{{rev:Card title}}"`) so the file stays valid JSON, and expands to a
  bare number.

## Interface (section 5)

- **Semantic zoom is click-to-focus**, with View Transitions to keep the sense of zooming in and
  out (shared element names for subjects and zones). Continuous geometric zoom is an open
  decision (section 12).
- **The subject page follows the approved prototype.** A neutral header, then the zones in two
  columns, each in its own color with a zoom icon and up to three preview rows (a dashed "+N more
  cards" row when it holds more). A zone's color comes from its layout slot, which never
  changes, so it is stable without a stored column (section 5.6).
- **Level 4 is a side panel** on the zone page (`?card=<id>`), which section 5.4 allows. It keeps
  the zone visible behind the card.
- **`/cards/[cardId]`** resolves a card to its primary place and redirects there, for links that
  only know a card's id.
- **Visuals** are drawn from validated data by the app's own components (section 5.7): graph
  types (architecture, flow, hierarchy, states) with a small deterministic layered layout (no
  graph library), data types (comparison, timeline, figures) as tables, lists and bars. Stable
  positions for the same input, cycles and loops drawn around the side, inferred edges dashed
  with a note (test A17). Each group gets a column band of its own, so its boundary never
  encloses a node outside it. Figures share a bar scale only with rows of the same unit. An
  element that refers to a card opens it; a visual lists the cards it is drawn from.
- **Where visuals appear.** A subject's visuals lead its page (the first is its overview), a
  zone's sit above its cards, a card's in its panel. Mechanism cards are ordinary tiles; their
  diagram, if any, is a visual.
- **The capture result** shows what changed, where the knowledge of the text went (new, added to
  existing cards, already known, left out), what the model flagged as worth a look, and the
  units it left out with its reasons, then each step with what it found or wrote, its model,
  tokens and cost.
- **The last location is restored once, at launch.** Every navigation saves it.

## Not built yet

From the specification, deliberately left for later milestones: a local model provider, user
corrections and source removal, export, and the M3 pilot features.
