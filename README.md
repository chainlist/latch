# Vestige

A local-first spatial knowledge map for work you only see once. Paste a meeting summary, a
transcript or a review; Vestige keeps the source, extracts the knowledge it contains and files it
on a stable map you can zoom into:

1. **Map**: every subject, each in its own color and place.
2. **Subject**: its overview diagram and its zones.
3. **Zone**: its cards, grouped by kind (how it works, decisions, open questions, next steps).
4. **Card**: the full card, with its evidence quoted from the sources, related knowledge and
   history.

Every claim shows whether it was agreed, only proposed, reported, unresolved or disputed, and
links back to the exact excerpt it came from. Everything stays on your machine.

## Status

Milestones M0 and M1 of the [specification](docs/product-spec.md): the four-level map, SQLite
persistence, capture with deduplication, the full integration pipeline (validation, atomic apply,
undo), search and the synthetic sample map.

No extraction provider is configured yet (open decision in the specification), so a pasted
capture is stored and can be retried once one is. Use **Load sample map** on the empty map to
explore the interface with synthetic data.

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
