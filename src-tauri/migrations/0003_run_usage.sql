-- Vestige schema v3: what each run's provider call consumed (tokens and the
-- estimated cost, as JSON: `domain::run::Usage`). Recorded as soon as the
-- provider answers, so a run that fails afterwards still shows its cost.
-- Null for runs made before, and for providers that report no usage.

ALTER TABLE integration_runs ADD COLUMN usage_json TEXT;
