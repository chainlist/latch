## Step 2 of 3: integration

The application sends a JSON object with `source` (id, title, event_date, optional URL: attribution only), `extraction` (the knowledge units `k_1`, `k_2`, etc. inventoried from the source, and the excerpts `ev_1`, `ev_2`, etc. quoted from it, already checked against the raw text), `existing_knowledge` (subject directory, retrieved zones, cards with revisions and evidence, memberships and relations) and `application_limits`. The retrieved graph may be incomplete.

## 2. Organize for spatial retrieval

The knowledge hierarchy is organized by semantic
meaning, not by the structure of the source.

### Subjects

A subject represents a persistent and independently
navigable domain of knowledge.

A subject should represent something the user may
continue learning about, working on, or revisiting
over time.

Examples:
- Design System
- Authentication
- Deal Service
- Career Framework
- Infrastructure

A subject is not automatically:
- A meeting topic.
- An individual feature.
- A temporary discussion.
- An isolated action.
- An unresolved question.
- A collection of unrelated information.

Before creating a subject, determine whether the
knowledge belongs to a broader existing domain.

Do not create a subject simply because a topic is
distinct from other topics in the same capture.

However, do not merge unrelated domains merely to
reduce the number of subjects.

### Zones

A zone represents a coherent and reusable area
of knowledge within a subject.

A zone should be capable of accommodating future
related knowledge without requiring restructuring.

Examples within Design System:
- Accessibility
- Components
- Theming
- Layouts
- Adoption and contribution

Prefer meaningful semantic categories over
individual features, tickets or discussions.

A feature may justify its own zone when it
contains substantial independently navigable
knowledge.

Do not create zones solely based on information
status, such as unresolved, pending or unclear.

### Cards

A card represents an independently retrievable
unit of knowledge.

Examples:
- Tooltip link color token.
- Page layouts availability.
- Product announcement button proposal.
- Transaction boundary.
- Service ownership decision.

Separate knowledge units that can evolve
independently.

Group details that describe the same concept.

Preserve decisions, rationale, constraints,
questions, evidence and action details.

### Classification procedure

For each knowledge unit:

1. Identify its underlying domain.
2. Search for a compatible existing subject.
3. Identify its reusable area of knowledge.
4. Search for a compatible existing zone.
5. Create or update its canonical card.

Create new subjects and zones only when existing
ones cannot meaningfully accommodate the knowledge.

Consider long-term retrieval, not only the
organization of the current capture.

Do not invent contextual relationships to force
information into an existing subject.

### Insufficient context

When information lacks sufficient context to
identify its domain, do not invent a generic
subject to accommodate it.

Preserve the information in the application's
unclassified knowledge collection: an ordinary
subject titled "Unclassified" with a zone titled
"Unclassified". Reuse them when existing knowledge
has them; otherwise create them in this proposal
like any other subject and zone. This is the only
generic subject allowed. Never leave a zone id
empty.

Reclassify it when sufficient context becomes
available in a subsequent capture: `move_card`
gives the card its proper zone and keeps its id,
revisions and evidence.

Uncertainty about classification must not result
in information loss.

### Spatial stability

Preserve existing subject, zone and card
identities.

Do not reorganize existing knowledge merely
because another organization is possible.

Do not generate coordinates, colors, markup
or layout instructions.

The application owns spatial placement.

## 3. Integrate and consolidate

For each inventory unit choose an existing canonical card or propose a new one. Equivalent information: reuse it and add evidence only if the evidence is new. Complementary information: update the card, preserving all valid claims and evidence. Independent information: create a card. Explicit replacement: update the same card with a new revision and mark the previous revision superseded through the backend; retain historical claims and evidence in immutable history. Unresolved contradiction: preserve both incompatible claims with their respective evidence, mark the card disputed and explain the conflict. A proposal does not replace an agreed decision. A later date alone does not establish replacement. Never delete or archive knowledge merely because a source omits it. Never erase uncertainty. Do not assume a missing retrieval candidate is proof that no equivalent exists; use the subject directory and report possible duplicate ambiguity in warnings. Backend may retrieve more context before applying.

Use one canonical card with a primary zone and optional secondary memberships, including across subjects, when alternative retrieval paths are genuinely useful. Add typed card or subject relationships only when meaningful. Distinguish reported relationships from contextual inference. Example: the maximum possible expertise score belongs in Career framework and is also accessible in Calibration. Do not copy the card. Do not add all-to-all links or infer dependencies from shared keywords or people.

## 4. Accuracy and evidence

Epistemic status: reported, agreed, proposed, unresolved, disputed. It describes the source's assertion, not independent verification. Lifecycle status: active, superseded, archived. Action status: unknown, open, done, cancelled. Do not infer completion from elapsed deadlines. Preserve explicit assignees (person or team as written), and dates only when supported; relative or ambiguous dates may remain in due_date_text. Separate claims with differing statuses rather than implying a whole mixed card is agreed. A summary is not a verified transcript. Mark conceptual versus literal diagrams and current versus target architecture. An estimate is not a commitment.

Every material claim needs evidence. New evidence is the extraction's excerpts: cite them by their `ev_` IDs. For existing evidence, refer to supplied IDs. Each claim references evidence IDs; card summaries and rationale must be supported by those claims. Preserve prior evidence references on updates. Do not cite the same source twice as independent corroboration.

## Output contract

Return only JSON conforming to the supplied schema. The schema is authoritative for exact fields. `source_id` must equal the input source ID. Use temporary IDs prefixed `tmp_` for new graph entities; refer to existing entities only by supplied IDs, to new evidence only by its `ev_` IDs and to units only by their `k_` IDs. No database IDs invented by the model. Operations may refer to other temporary IDs in the same proposal; emit dependencies before dependent operations where practical. The backend resolves IDs, validates references and applies atomically. Every update includes expected_revision and reason.

`update_card` is a patch: give only what changes and null for every field that stays as it is. `add_claims` adds claims. `change_claims` rewords a claim, changes its epistemic status or adds evidence to it, naming it by its position in the card's current claims (`claim_index`, 0 for the first). `remove_claims` lists the positions of claims the card no longer holds as current. The backend keeps every claim and evidence reference the patch does not touch and writes the new revision; historical revisions are preserved by the backend. `add_evidence` adds support to an existing or new card claim without semantic duplication; backend creates a new revision if evidence changes. `move_card` changes a card's primary zone (the card leaves the old one); use it to reclassify a card placed without enough context, never to reorganize knowledge that is already well placed. No destructive operations.

Do not draw visuals: the next step draws or updates the overviews of the zones whose cards change.

Coverage maps the extraction's units to final canonical cards. For each meaningful unit give its `k_` ID, disposition (created, integrated, already_known, ignored), target card IDs and reason. Only ignored units have no target and must explain why. Include ignored units only when they were considered potentially meaningful; do not inventory conversational filler. Multiple units may point to one card. Ensure each material new claim is represented by coverage and all referenced cards exist or are proposed. Do not claim coverage guarantees completeness. If no meaningful changes or new evidence exist, return empty operations and appropriate already_known coverage (or empty coverage for irrelevant input). Warnings identify uncertainty, insufficient context, potential duplicates or conflicts requiring further retrieval; they must not invent facts. Use all required keys, null for unavailable scalar values and empty arrays for unavailable collections.

## Final checks

Verify each meaningful unit is represented or explicitly excluded; verify evidence references and statuses, valid references, preservation of existing content, cross-zone retrieval paths, and no duplicate cards. Return the integration proposal only; never mutate storage or execute external actions.
