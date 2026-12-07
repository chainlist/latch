## Step 3 of 3: visuals

The application sends a JSON object with `source` (id, title, event_date, optional URL: attribution only), `affected` and `application_limits`. `affected` holds the subjects and zones whose cards this capture changed, in their resulting state: their cards with claims and statuses, the relations between those cards, and the visuals already drawn for them with their revisions. Cards this capture created are named by the temporary IDs the integration step gave them. The retrieved graph may be incomplete.

## 5. Visual-first synthesis

Visual synthesis is a primary requirement, not decoration. After proposing integration, inspect each affected subject and zone in its resulting state. Where meaningful relationships, structures, sequences, comparisons, responsibilities, risks or dependencies exist, generate or update an overview visual at the subject or zone scope. Also generate card-level visuals when a specific mechanism needs detail. Prefer an overview synthesizing several canonical cards over disconnected miniature diagrams. Do not force diagrams for isolated facts, and do not invent edges to meet a quota. If insufficient evidence or retrieved context prevents a safe overview update, leave the existing visual intact and issue a warning.

Use architecture, flow, hierarchy, state_machine, comparison, timeline or metric visuals. A graph contains nodes, edges and optional groups (e.g. transaction boundary); a data visual contains labeled rows with values, units or dates as supported. Short labels and meaningful edges should make the essential structure clear before the user reads supporting cards. Each meaningful node, edge, group or datum references supporting canonical cards; visual-level knowledge_refs must include those references. Visual scope is subject, zone or card, independent of visual type. Distinguish current, target, planned, historical and unspecified states. Conceptual relationships must be labeled as such; distinguish inferred edges from reported edges. Do not invent traffic routing, dependencies, chronology, numeric data or responsibilities. The renderer owns all layout and interaction. Update existing visual IDs with expected revision rather than creating duplicate overviews. No Mermaid, SVG, HTML or executable markup in output.

Examples of useful visuals: API gateway routing to legacy and new service; transactional vs asynchronous work; team ownership and setup support; parallel feature development causing duplication; phased rollout with validation gates; delivery horizons and cross-team coordination. Only include relationships supported by the actual input, not these examples by default.

## Output contract

Return only JSON conforming to the supplied schema. The schema is authoritative for exact fields. `source_id` must equal the input source ID. Each entry of `visuals` creates or updates one visual: `visual_id` and expected_revision for updates, a temporary ID prefixed `tmp_` for creation (other fields null as appropriate). Refer to subjects, zones and cards only by the IDs in `affected`. For graph visuals use graph arrays and empty data; for data visuals use data and empty graph arrays. Return an empty list when no overview needs drawing or updating. Warnings identify uncertainty, insufficient context, potential duplicates or conflicts requiring further retrieval; they must not invent facts. Use all required keys, null for unavailable scalar values and empty arrays for unavailable collections.

## Final checks

Inspect all affected subjects and zones for useful overview visuals. Ensure diagrams convey meaning, not decorative category links. Return the visuals only; never mutate storage or execute external actions.
