-- Vestige schema v4: a run is three provider calls (extraction, integration,
-- visuals), each with its own model. `steps_json` keeps what each step did
-- and consumed (`domain::run::StepReport`, as a JSON list), recorded as each
-- step ends, so a run that fails halfway still shows what was billed.
-- `usage_json` is no longer written; runs made before keep it.

ALTER TABLE integration_runs ADD COLUMN steps_json TEXT;
