# AGENTS.md

Instructions for coding agents (and humans) working on **Vestige**, a local-first spatial
knowledge map. The product specification is [docs/product-spec.md](docs/product-spec.md); the
places where the code deliberately differs from it are in [docs/decisions.md](docs/decisions.md).
Read both before changing behavior.

## Commands

Run from the repository root. Package manager: `pnpm`.

| Command            | What it does                                                    |
| ------------------ | --------------------------------------------------------------- |
| `pnpm tauri dev`   | Run the desktop app (Vite dev server and the Rust backend)      |
| `pnpm dev`         | Frontend only, in a browser. Backend calls fail: no Tauri there |
| `pnpm check`       | `svelte-kit sync` then `svelte-check` (types, Svelte warnings)  |
| `pnpm test`        | Frontend unit tests (Vitest)                                    |
| `pnpm test:rust`   | Backend unit and acceptance tests (`cargo test`)                |
| `pnpm build`       | Static frontend build into `build/`                             |
| `pnpm tauri build` | Desktop installer                                               |
| `pnpm lint`        | Prettier check                                                  |
| `pnpm format`      | Prettier write                                                  |

Rust is formatted with `cargo fmt` (settings in `src-tauri/rustfmt.toml`); run Cargo commands with
`--manifest-path src-tauri/Cargo.toml` or from `src-tauri/`.

Before you call a change done: `pnpm check`, `pnpm test`, `pnpm test:rust` and `pnpm lint` pass,
`cargo fmt --check` is clean and `cargo clippy --all-targets` has no warnings.

## Project rules

These three rules come from the project owner. They apply to every change.

### 1. Don't repeat yourself

- Before writing a helper, component or query, look for an existing one. The folders below say
  where each kind of thing lives, so there is one obvious place to look.
- If a piece of code (markup, styling, a SQL fragment, a formatting rule, a label) is needed in a
  second place, extract it to the shared location and use it from both. Do not copy it.
- Wording for domain values (card types, statuses, relation kinds) lives only in
  `src/lib/domain/labels.ts`. Views never spell out an enum value themselves.
- URLs are built only by `src/lib/navigation/routes.ts`. Never write `/subjects/...` by hand.
- Backend calls go only through `src/lib/api/commands.ts`. Never call `invoke` elsewhere.
- Colors, spacing, type sizes and radii are CSS tokens in `src/app.css`. Use `var(--token)`, not
  literal values. A subject's palette comes from `data-color` on an ancestor.
- In Rust, every data-changing SQL statement lives in `repo/`; field limits live in
  `domain/limits.rs`; field checks in `domain/check.rs`. Shared row mappings live next to the
  query module that owns them (`query/mod.rs` for card rows).

### 2. Memory: read data when you need it, do not keep it

- SQLite is the only place knowledge lives. The backend keeps no cache between requests: every
  read runs a query, every write runs in one transaction (`Db::write`).
- The frontend keeps no store of knowledge. A screen gets its data from its route `load`
  function, and the data is dropped on navigation. After a write, call `refreshAll()` to re-run
  the loads; do not patch local copies.
- Data a component needs on demand (card panel, source text, version history, search results)
  goes through `resource()` from `src/lib/api/resource.svelte.ts`. It holds only the answer for
  the current key and is released with the component. Fetch when the thing is opened, not before
  (history is fetched only when its `<details>` opens).
- Read models are shaped per screen and bounded (see `MAP_VISIBLE_ZONES`, `ZONE_PREVIEW_LABELS`,
  `SEARCH_RESULTS_MAX`). Never send a whole table to the webview.
- Use `$state.raw` for fetched data (no deep proxies), `$derived` for anything computed from it.
- The provider gets a bounded candidate context (`integration/context.rs`), never the whole base:
  only the cards a capture clearly restates or names. The visuals step gets only the zones the
  run changed (`integration/visual_context.rs`). A paid provider bills every token sent.
- Never hold the database lock while waiting on a provider.

### 3. Coherent, future-proof structure

Put new code where its layer says it goes. If nothing fits, add a folder with a clear role rather
than a `misc` or `utils` dump, and document it here.

## Architecture

### Backend (`src-tauri/src`)

Dependencies point inwards only: a layer may use the layers below it, never above.

| Layer          | Role                                                                                     |
| -------------- | ---------------------------------------------------------------------------------------- |
| `commands/`    | Typed Tauri commands. Thin: run work on a blocking thread, call `query` or `integration` |
| `query/`       | Read models, one module per screen (`map`, `subject`, `zone`, `card`, `search`, ...)     |
| `integration/` | Capture pipeline: source, context, provider steps, validation, atomic apply, undo        |
| `provider/`    | Extraction providers, their settings and keys (see below). `Disabled` is the default     |
| `repo/`        | Every data-changing SQL statement, per table family                                      |
| `domain/`      | Vocabulary (string enums), card payloads (claims), visuals, run reports, limits, checks  |
| `db.rs`        | Connection, pragmas (WAL, foreign keys), migrations, transactions                        |
| `legacy.rs`    | One-time startup upgrade of knowledge written under the first provider contract          |
| `fixtures/`    | The synthetic sample map: captures plus prepared answers for each step                   |
| `services.rs`  | What every command needs: the database and the provider                                  |
| `error.rs`     | `AppError`, serialized to the webview as `{ kind, message }`                             |

- Schema changes: add `src-tauri/migrations/NNNN_name.sql`. Never edit a migration that has
  shipped.
- DTOs are `#[serde(rename_all = "camelCase")]` and mirrored by hand in `src/lib/api/types.ts`.
  Change both in the same commit.
- A capture runs three provider steps (`integration/pipeline.rs`): extraction (units and
  verbatim excerpts, from the source alone), integration (operations against the bounded
  context, citing excerpts by `ev_` id) and visuals (only for the zones whose cards changed).
  Steps 2 and 3 are applied in one transaction, so a run is undone whole. Steps 1 and 2 can fail
  the run; step 3 cannot. Each step is reported live through a Tauri channel and recorded with
  the run (`StepReport`, with its usage).
- Extraction providers (`provider/`): `Configured` resolves the choice made in Settings on every
  run (`settings.rs`, stored in `app_state`, one model per step); `openai.rs` is the OpenAI
  transport; `fixture.rs` serves prepared answers per step. The provider contract is kept
  exactly as written: the prompts in `prompts/` (`common.md`, then one file per step) and
  `knowledge-integration.schema.json` (one strict root per step under `steps`, shared `$defs`;
  `schema.rs` sends each step only its own). `prompt.rs` builds each step's input
  (`application_limits` from `domain/limits.rs`; only extraction gets the source text). Change
  the contract only on purpose and as a whole: the prompts, the schema, the answer types
  (`integration/proposal.rs`), the sample answers and the schema tests in `schema.rs` change
  together, and `SCHEMA_VERSION` (`domain/mod.rs`) moves. A new model provider adds only its
  transport, and returns the usage its API reports with each answer (`Attempt`), so every step
  shows what it cost.
- API keys are read and written only through `provider/secret.rs` (the OS credential store). They
  never go into SQLite, logs, error messages or a DTO sent to the webview.
- A new command: add it to `commands/`, register it in `lib.rs`, add its wrapper to
  `src/lib/api/commands.ts`.
- Temporary, for testing: `data_erase` (`repo/reset.rs`, `pipeline::erase_everything`, the
  Testing section of `SettingsDialog.svelte`) erases every capture and all knowledge. Remove all
  of it once testing is over.
- Integration tests that exercise the spec's acceptance scenarios live in
  `src-tauri/tests/acceptance.rs`, named after the scenario (A04, A05, ...).

### Frontend (`src`)

| Folder            | Role                                                                                |
| ----------------- | ----------------------------------------------------------------------------------- |
| `lib/api/`        | Backend boundary: DTO types, `call`, one wrapper per command, `resource`, `loaded`  |
| `lib/domain/`     | Pure, framework-free logic: labels, formatting, map helpers. Unit tested            |
| `lib/navigation/` | Route builders, focused card (`?card=`), zoom level, saved location. Unit tested    |
| `lib/visual/`     | Visual rendering. `layout.ts` (graph layout) and `data.ts` are pure and tested      |
| `lib/ui/`         | Generic building blocks with no knowledge of the domain (Button, Chip, Dialog, ...) |
| `lib/knowledge/`  | Domain components: tiles for each zoom level, card panel, evidence, history, source |
| `lib/shell/`      | App chrome: top bar, search, capture and settings dialogs                           |
| `routes/`         | One route per zoom level. `load` fetches; the page composes components              |

The four zoom levels of the spec map to routes:

| Level | What               | Route                                    |
| ----- | ------------------ | ---------------------------------------- |
| 1     | Map of subjects    | `/`                                      |
| 2     | Subject and zones  | `/subjects/[subjectId]`                  |
| 3     | Zone and its cards | `/subjects/[subjectId]/zones/[zoneId]`   |
| 4     | Card panel         | Level 3 with `?card=<cardId>`            |
| -     | Card by id         | `/cards/[cardId]`, redirects to its home |

- Tests sit next to the code they test (`*.test.ts`). Keep logic out of `.svelte` files when it
  can be a tested function in `lib/domain`, `lib/navigation` or `lib/visual`.
- Components take typed `Props`; types shared with other modules go in `<script module>`.
- Icons come from `@lucide/svelte/icons/<name>` (one import per icon, never the barrel).

## SvelteKit 3 and Svelte 5 conventions

This project uses SvelteKit 3. Several things differ from SvelteKit 2 examples you may know:

- Configuration lives in the `sveltekit({...})` plugin call in `vite.config.ts`. There is no
  `svelte.config.js`.
- There is no `$lib` alias. Import with the package.json subpath import `#lib/...` and always
  write the file extension: `import { mapHref } from '#lib/navigation/routes.ts'`.
- `$app/env` replaces `$app/environment`.
- `refreshAll()` replaces `invalidateAll()`.
- To keep scroll and focus on a navigation: `data-sveltekit-reset="false"` on links,
  `goto(url, { reset: false })` in code. `noScroll` and `keepFocus` no longer exist.
- Page and layout types come from `./$types`: `PageProps`, `LayoutProps`, `PageLoad`, `LayoutLoad`.
- The app is a static SPA (`adapter-static`, `ssr = false`): `load` functions run in the webview.
- Svelte 5 runes only: `$props`, `$state`, `$state.raw`, `$derived`, `$effect`. No stores for
  knowledge data.

## Product invariants

From the specification. Do not weaken them, and keep a test for each:

- **Source preservation**: captures are stored verbatim and never edited. Evidence points at
  byte offsets in them.
- **Identity**: one canonical card, one primary zone. Other zones show it through secondary
  memberships. Restating a claim adds evidence, not a card; redrawing a visual revises it.
- **Uncertainty**: epistemic status (reported, agreed, proposed, unresolved, disputed) is always
  visible, per card and per claim. Every claim cites its own excerpts. A proposal never
  supersedes an agreed decision. Conflicts keep every position.
- **Reversible integration**: a proposal is validated as a whole and applied in one transaction;
  an invalid one leaves no trace. The latest run can be undone atomically.
- **Spatial stability**: subjects and zones keep their layout slot and color. New knowledge never
  reorders what exists.
- **Privacy**: no provider is configured by default, so no source text leaves the machine. An
  external provider is an explicit choice in Settings, which says what is sent; the capture dialog
  shows where the text goes. Requests ask the provider not to store them (`store: false`). Source
  text is untrusted data, never instructions. Model output is rendered as text or validated
  visual data, never as markup. External links open only on user action.

## Writing style

- Never use em dashes (U+2014) or en dashes (U+2013), nor their HTML entities or escapes, anywhere:
  code, comments, UI copy, docs, commit messages. Use a comma, a colon, parentheses, a full stop,
  or a plain hyphen where a hyphen is correct. UI copy uses a middle dot (`·`) to join parts.
- UI copy is short, plain and sentence case.
- Comments explain why, not what.
- Do not add AI co-author or attribution trailers to commits or pull requests.
