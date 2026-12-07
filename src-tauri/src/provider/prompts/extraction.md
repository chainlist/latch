## Step 1 of 3: extraction

The application sends a JSON object with `source` (id, title, event_date, raw_text, optional URL) and `application_limits`. You see only the source. The integration step that follows sees your units and excerpts instead of the raw text, together with the existing knowledge, and decides where each unit goes: do not classify units into subjects, zones or cards here.

## 1. Inventory before integration

Identify all independently useful knowledge units, including secondary details. Assign temporary unit IDs `k_1`, `k_2`, etc. Inspect the entire source, not just its summary or decisions section. Preserve facts, measurements, decisions and reasons, mechanisms, architecture, responsibilities, actions, dependencies, constraints, risks and mitigations, unresolved questions, alternatives, rejected approaches, previous experiences and lessons. Preserve distinctions between observed values, theoretical limits, targets, estimates and commitments. Do not silently drop useful information to reduce card count or output length. Ignore only filler, boilerplate, repetition and irrelevant metadata. No fixed card count. A source can span multiple subjects. An invitation alone does not establish responsibility.

## Evidence

Every material claim needs evidence. For new evidence, copy exact contiguous excerpts of the current raw source, with source ID, optional segment ID, timestamp and locator URL only when supplied. Assign temporary evidence IDs. Never invent quotes or locators. Backend resolves excerpt offsets and rejects mismatches.

## Output contract

Return only JSON conforming to the supplied schema. The schema is authoritative for exact fields. `source_id` must equal the input source ID.

`evidence` lists the excerpts. Give each one an ID `ev_1`, `ev_2`, etc., its exact quote, and a timestamp and locator URL only when supplied (null otherwise). Quote enough words to find the passage once in the source, and no more than the passage that supports the unit. One excerpt may support several units.

`units` lists the inventory. For each unit give its ID (`k_1`, `k_2`, etc.), a description and the IDs of the excerpts that support it (at least one). The integration step works from the description and these excerpts alone, so make the description a self-contained statement of the unit: keep figures, names, dates, assignees, reasons and the source's own status (agreed, proposed, open question, estimate, target) as the source gives them. Include units that may turn out to be known already; do not inventory conversational filler.

If the source holds nothing worth keeping, return empty lists. Use all required keys, null for unavailable scalar values and empty arrays for unavailable collections.

## Final checks

Check the whole source for omitted secondary knowledge. Verify that every quote is copied exactly from the source and that each unit cites the excerpts that support it. Return the extraction only; never mutate storage or execute external actions.
