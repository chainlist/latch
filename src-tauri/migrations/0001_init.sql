-- Vestige schema v1. See docs/product-spec.md section 4.4 and docs/decisions.md
-- for the columns this schema adds to the specification's minimum contract.
-- Never edit a migration that has shipped: add a new numbered file instead.

-- Immutable original captures. `content_hash` makes an identical capture a no-op.
CREATE TABLE sources (
    id           TEXT PRIMARY KEY NOT NULL,
    title        TEXT,
    captured_at  TEXT NOT NULL,
    event_date   TEXT,
    raw_text     TEXT NOT NULL,
    content_hash TEXT NOT NULL UNIQUE,
    external_id  TEXT,
    source_url   TEXT
);

-- One auditable batch of changes proposed for a source.
CREATE TABLE integration_runs (
    id              TEXT PRIMARY KEY NOT NULL,
    source_id       TEXT NOT NULL REFERENCES sources (id),
    status          TEXT NOT NULL CHECK (status IN ('queued', 'processing', 'completed', 'failed', 'undone')),
    operations_json TEXT,
    changes_json    TEXT,
    summary_json    TEXT,
    created_at      TEXT NOT NULL,
    completed_at    TEXT,
    error           TEXT
);
CREATE INDEX integration_runs_by_source ON integration_runs (source_id);
CREATE INDEX integration_runs_by_status ON integration_runs (status, completed_at);

CREATE TABLE subjects (
    id               TEXT PRIMARY KEY NOT NULL,
    title            TEXT NOT NULL,
    description      TEXT,
    color_key        TEXT NOT NULL,
    layout_slot      INTEGER NOT NULL UNIQUE,
    overview_card_id TEXT REFERENCES cards (id) DEFERRABLE INITIALLY DEFERRED,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    archived_at      TEXT
);

CREATE TABLE zones (
    id          TEXT PRIMARY KEY NOT NULL,
    subject_id  TEXT NOT NULL REFERENCES subjects (id),
    title       TEXT NOT NULL,
    description TEXT,
    layout_slot INTEGER NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    archived_at TEXT,
    UNIQUE (subject_id, layout_slot)
);

CREATE TABLE cards (
    id                 TEXT PRIMARY KEY NOT NULL,
    type               TEXT NOT NULL CHECK (type IN ('fact', 'decision', 'mechanism', 'question', 'action', 'risk', 'reference')),
    current_version_id TEXT REFERENCES card_versions (id) DEFERRABLE INITIALLY DEFERRED,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL
);

-- Immutable revisions. The card's current version is `cards.current_version_id`.
CREATE TABLE card_versions (
    id               TEXT PRIMARY KEY NOT NULL,
    card_id          TEXT NOT NULL REFERENCES cards (id),
    revision         INTEGER NOT NULL CHECK (revision >= 1),
    title            TEXT NOT NULL,
    summary          TEXT NOT NULL,
    payload_json     TEXT NOT NULL DEFAULT '{}',
    epistemic_status TEXT NOT NULL CHECK (epistemic_status IN ('reported', 'agreed', 'proposed', 'unresolved', 'disputed')),
    lifecycle_status TEXT NOT NULL CHECK (lifecycle_status IN ('active', 'superseded', 'archived')),
    effective_date   TEXT,
    reason           TEXT,
    run_id           TEXT REFERENCES integration_runs (id),
    created_at       TEXT NOT NULL,
    UNIQUE (card_id, revision)
);

CREATE TABLE memberships (
    card_id     TEXT NOT NULL REFERENCES cards (id),
    zone_id     TEXT NOT NULL REFERENCES zones (id),
    is_primary  INTEGER NOT NULL CHECK (is_primary IN (0, 1)),
    layout_slot INTEGER NOT NULL,
    PRIMARY KEY (card_id, zone_id)
);
-- At most one primary location per card; the integration layer guarantees one.
CREATE UNIQUE INDEX memberships_one_primary ON memberships (card_id) WHERE is_primary = 1;
CREATE INDEX memberships_by_zone ON memberships (zone_id, layout_slot);

-- Offsets are UTF-8 byte offsets into sources.raw_text, end exclusive.
CREATE TABLE evidence (
    id              TEXT PRIMARY KEY NOT NULL,
    version_id      TEXT NOT NULL REFERENCES card_versions (id),
    source_id       TEXT NOT NULL REFERENCES sources (id),
    start_offset    INTEGER NOT NULL CHECK (start_offset >= 0),
    end_offset      INTEGER NOT NULL,
    excerpt         TEXT NOT NULL,
    locator_url     TEXT,
    timestamp_label TEXT,
    supports        TEXT,
    CHECK (end_offset > start_offset),
    UNIQUE (version_id, source_id, start_offset, end_offset)
);
CREATE INDEX evidence_by_source ON evidence (source_id);

CREATE TABLE relations (
    id           TEXT PRIMARY KEY NOT NULL,
    from_card_id TEXT NOT NULL REFERENCES cards (id),
    to_card_id   TEXT NOT NULL REFERENCES cards (id),
    kind         TEXT NOT NULL CHECK (kind IN ('related_to', 'depends_on', 'explains', 'contradicts', 'supersedes', 'part_of')),
    inferred     INTEGER NOT NULL CHECK (inferred IN (0, 1)),
    rationale    TEXT,
    CHECK (from_card_id <> to_card_id),
    UNIQUE (from_card_id, to_card_id, kind)
);
CREATE INDEX relations_by_target ON relations (to_card_id);

CREATE TABLE subject_relations (
    id              TEXT PRIMARY KEY NOT NULL,
    from_subject_id TEXT NOT NULL REFERENCES subjects (id),
    to_subject_id   TEXT NOT NULL REFERENCES subjects (id),
    kind            TEXT NOT NULL CHECK (kind IN ('related_to', 'depends_on', 'explains', 'contradicts', 'supersedes', 'part_of')),
    inferred        INTEGER NOT NULL CHECK (inferred IN (0, 1)),
    rationale       TEXT,
    CHECK (from_subject_id <> to_subject_id),
    UNIQUE (from_subject_id, to_subject_id, kind)
);
CREATE INDEX subject_relations_by_target ON subject_relations (to_subject_id);

-- Small key/value store for UI state that must survive a restart (last location).
CREATE TABLE app_state (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

-- Full-text index over what the user can navigate to. Kept current by
-- `repo::search` on every write, so it only ever holds current versions.
CREATE VIRTUAL TABLE search_index USING fts5 (
    kind UNINDEXED,
    ref_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);
