# Vestige

A local-first spatial knowledge map for work you only see once. Paste a meeting summary, a
transcript or a review; Vestige keeps the source, extracts the knowledge it contains and files it
on a stable map you can zoom into:

1. **Map**: every subject, each in its own color and place.
2. **Subject**: its overview visuals and its zones.
3. **Zone**: its visuals and its cards, grouped by kind (how it works, decisions, open
   questions, next steps).
4. **Card**: the full card, its claims with the excerpts quoted from the sources, its visuals,
   related knowledge and history.

Every claim shows whether it was agreed, only proposed, reported, unresolved or disputed, and
links back to the exact excerpts it came from. Visuals (architecture, flows, states,
comparisons, timelines, figures) are drawn from the cards they sum up and lead back to them.
Your knowledge is stored on your machine; captures leave it only if you choose an online
extraction provider.

## Status

Milestones M0 to M2 of the [specification](docs/product-spec.md): the four-level map, SQLite
persistence, capture with deduplication, the full integration pipeline (validation, atomic apply,
undo), search, the synthetic sample map and an OpenAI extraction provider.

Captures are organized by an extraction provider you choose. Out of the box there is none: a
pasted capture is saved on your machine and can be retried later. Use **Load sample map** on the
empty map to explore the interface with synthetic data.

## Organizing captures with OpenAI

1. Create an API key on [OpenAI](https://platform.openai.com/api-keys).
2. In Vestige, open **Settings** (gear icon in the top bar), choose **OpenAI** and paste the key.
   Each step has its own model: `gpt-6-luna` extracts and draws, `gpt-6.1-terra` integrates, by
   default. Any model your account can use works.
3. **Save**. Vestige checks the key and each model with OpenAI (no knowledge is sent for that).

From then on, each capture goes through up to three steps, shown as they run: the text alone is
sent to find the knowledge in it; what was found is sent with the titles of your subjects and
zones and, for the cards it clearly restates, their claims and the excerpts they cite, to file
it; then the zones it changed are sent to update their visuals. Every answer is checked before
anything is filed, and the result says where the knowledge of the text went, what is worth a
second look, and the tokens and estimated cost of each step (about $0.03 for a typical meeting
summary). Requests are sent with storage turned off. The key is kept in the system credential
store (Windows Credential Manager), never in Vestige's database. Only capture material you are
allowed to share with OpenAI.

## Development

Requirements: Node 22.17 or later, pnpm, a Rust toolchain and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform (Windows is
the first target).

```sh
pnpm install
pnpm tauri dev
```

Checks: `pnpm check`, `pnpm test`, `pnpm test:rust`, `pnpm lint`. See [AGENTS.md](AGENTS.md) for
the architecture, conventions and project rules, and [docs/decisions.md](docs/decisions.md) for
where the implementation differs from the specification.

## Data

The database is `vestige.db` in the app data folder (`%APPDATA%\com.vestige.desktop` on Windows).
It is not encrypted: rely on the operating system's disk protection for sensitive material.

A database from an earlier version is upgraded the first time the new version starts: every
card's fields become claims with their excerpts, and diagrams become visuals. Captures organized
before the upgrade can no longer be undone.
