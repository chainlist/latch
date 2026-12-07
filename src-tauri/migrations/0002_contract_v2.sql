-- Vestige schema v2: the V2 knowledge-integration contract
-- (src/provider/prompt.md and src/provider/knowledge-integration.schema.json).
-- Card payloads hold claims, each with its own evidence; visuals become
-- versioned entities of a subject, zone or card. Payloads, diagrams and
-- subject overviews written under contract 1 are converted once at startup
-- by `legacy::upgrade` (src/legacy.rs). From now on `subjects.overview_card_id`
-- and `evidence.supports` are no longer written.

CREATE TABLE visuals (
    id                 TEXT PRIMARY KEY NOT NULL,
    scope              TEXT NOT NULL CHECK (scope IN ('subject', 'zone', 'card')),
    -- The subject, zone or card the visual belongs to, as `scope` says.
    -- Checked by the integration layer: SQLite cannot point one column at
    -- three tables.
    owner_id           TEXT NOT NULL,
    current_version_id TEXT REFERENCES visual_versions (id) DEFERRABLE INITIALLY DEFERRED,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL
);
CREATE INDEX visuals_by_owner ON visuals (scope, owner_id);

-- Immutable revisions, like card_versions. `content_json` holds the title,
-- type, state, card references, nodes, edges, groups and data.
CREATE TABLE visual_versions (
    id           TEXT PRIMARY KEY NOT NULL,
    visual_id    TEXT NOT NULL REFERENCES visuals (id),
    revision     INTEGER NOT NULL CHECK (revision >= 1),
    content_json TEXT NOT NULL,
    reason       TEXT,
    run_id       TEXT REFERENCES integration_runs (id),
    created_at   TEXT NOT NULL,
    UNIQUE (visual_id, revision)
);

-- Relations gain the `mitigates` kind and keep the excerpts that state them
-- (`evidence_json`: resolved excerpts, as a list). SQLite cannot change a
-- CHECK constraint in place, so both tables are rebuilt. Nothing references
-- them.
CREATE TABLE relations_v2 (
    id            TEXT PRIMARY KEY NOT NULL,
    from_card_id  TEXT NOT NULL REFERENCES cards (id),
    to_card_id    TEXT NOT NULL REFERENCES cards (id),
    kind          TEXT NOT NULL CHECK (kind IN ('related_to', 'depends_on', 'explains', 'contradicts', 'supersedes', 'part_of', 'mitigates')),
    inferred      INTEGER NOT NULL CHECK (inferred IN (0, 1)),
    rationale     TEXT,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    CHECK (from_card_id <> to_card_id),
    UNIQUE (from_card_id, to_card_id, kind)
);
INSERT INTO relations_v2 (id, from_card_id, to_card_id, kind, inferred, rationale)
    SELECT id, from_card_id, to_card_id, kind, inferred, rationale FROM relations;
DROP TABLE relations;
ALTER TABLE relations_v2 RENAME TO relations;
CREATE INDEX relations_by_target ON relations (to_card_id);

CREATE TABLE subject_relations_v2 (
    id              TEXT PRIMARY KEY NOT NULL,
    from_subject_id TEXT NOT NULL REFERENCES subjects (id),
    to_subject_id   TEXT NOT NULL REFERENCES subjects (id),
    kind            TEXT NOT NULL CHECK (kind IN ('related_to', 'depends_on', 'explains', 'contradicts', 'supersedes', 'part_of', 'mitigates')),
    inferred        INTEGER NOT NULL CHECK (inferred IN (0, 1)),
    rationale       TEXT,
    evidence_json   TEXT NOT NULL DEFAULT '[]',
    CHECK (from_subject_id <> to_subject_id),
    UNIQUE (from_subject_id, to_subject_id, kind)
);
INSERT INTO subject_relations_v2 (id, from_subject_id, to_subject_id, kind, inferred, rationale)
    SELECT id, from_subject_id, to_subject_id, kind, inferred, rationale FROM subject_relations;
DROP TABLE subject_relations;
ALTER TABLE subject_relations_v2 RENAME TO subject_relations;
CREATE INDEX subject_relations_by_target ON subject_relations (to_subject_id);

-- What the model reported with a run: where each knowledge unit went, and
-- what it flagged for the user.
ALTER TABLE integration_runs ADD COLUMN coverage_json TEXT;
ALTER TABLE integration_runs ADD COLUMN warnings_json TEXT;
-- The contract a run was applied under. Runs of contract 1 recorded changes
-- this version cannot replay, so they cannot be undone.
ALTER TABLE integration_runs ADD COLUMN contract_version INTEGER NOT NULL DEFAULT 1;
