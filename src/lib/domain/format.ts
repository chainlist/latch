import type { ChangeSummary, CoverageCounts, RunUsage, StepReport } from '#lib/api/types.ts';

import { COVERAGE_DISPOSITIONS, PIPELINE_STEPS, STEP_STATUSES } from './labels.ts';

/** "1 card", "3 cards"; irregular plurals passed explicitly. */
export function count(n: number, singular: string, plural = `${singular}s`): string {
	return `${n} ${n === 1 ? singular : plural}`;
}

const SEPARATOR = ' · ';

/**
 * The one-line result of an integration (spec 3.1), for example
 * "1 subject created · 6 zones · 14 cards". Zero counts are left out.
 */
export function changeSummary(summary: ChangeSummary): string {
	const parts = [
		summary.subjectsCreated && `${count(summary.subjectsCreated, 'subject')} created`,
		summary.zonesCreated && count(summary.zonesCreated, 'zone'),
		summary.cardsCreated && count(summary.cardsCreated, 'card'),
		summary.cardsUpdated && `${count(summary.cardsUpdated, 'card')} updated`,
		summary.cardsMoved && `${count(summary.cardsMoved, 'card')} moved`,
		summary.evidenceAdded && `${count(summary.evidenceAdded, 'excerpt')} added`,
		summary.linksAdded && count(summary.linksAdded, 'link'),
		summary.visualsCreated && count(summary.visualsCreated, 'visual'),
		summary.visualsUpdated && `${count(summary.visualsUpdated, 'visual')} updated`
	].filter(Boolean);
	return parts.length ? parts.join(SEPARATOR) : 'Nothing new to add';
}

/**
 * How the knowledge found in a source was handled, for example
 * "3 new · 1 already known · 1 left out". Empty when nothing was reported.
 */
export function coverageSummary(coverage: CoverageCounts): string {
	return joinParts([
		coverage.created > 0 && `${coverage.created} ${COVERAGE_DISPOSITIONS.created}`,
		coverage.integrated > 0 && `${coverage.integrated} ${COVERAGE_DISPOSITIONS.integrated}`,
		coverage.alreadyKnown > 0 && `${coverage.alreadyKnown} ${COVERAGE_DISPOSITIONS.already_known}`,
		coverage.ignored > 0 && `${coverage.ignored} ${COVERAGE_DISPOSITIONS.ignored}`
	]);
}

const TOKENS = new Intl.NumberFormat('en-GB');

/**
 * What a provider call consumed and cost, for example
 * "18,240 tokens in (4,000 cached) · 2,950 out (1,100 reasoning) · about $0.07".
 * Empty when the provider reported nothing.
 */
export function usageSummary(usage: RunUsage | null | undefined): string {
	if (!usage) return '';
	const { inputTokens, cachedInputTokens, outputTokens, reasoningTokens, estimatedCostUsd } = usage;
	const cached = cachedInputTokens > 0 ? ` (${TOKENS.format(cachedInputTokens)} cached)` : '';
	const reasoning = reasoningTokens > 0 ? ` (${TOKENS.format(reasoningTokens)} reasoning)` : '';
	return joinParts([
		`${TOKENS.format(inputTokens)} tokens in${cached}`,
		`${TOKENS.format(outputTokens)} out${reasoning}`,
		estimatedCostUsd === null ? `no price known for ${usage.model}` : cost(estimatedCostUsd)
	]);
}

/**
 * An estimated cost in US dollars, to the cent, or to a tenth of a cent
 * below one: a step on a small model often costs a fraction of a cent.
 */
export function cost(usd: number): string {
	if (usd < 0.001) return 'under $0.001';
	return `about $${usd.toFixed(usd < 0.01 ? 3 : 2)}`;
}

/** A step as the run trace shows it: "Extracting knowledge…" while it runs. */
export function stepTitle(report: StepReport): string {
	const { title } = PIPELINE_STEPS[report.step];
	return report.status === 'running' ? `${title}…` : title;
}

/**
 * What a step that ended did and cost, for example
 * "12 units found · gpt-6-luna · 7,000 tokens · about $0.002", or why it was
 * skipped. Empty while the step runs.
 */
export function stepSummary(report: StepReport): string {
	if (report.status === 'running') return '';
	const { unit, skipped } = PIPELINE_STEPS[report.step];
	const usage = report.usage;
	return joinParts([
		report.status !== 'done' && STEP_STATUSES[report.status],
		report.status === 'skipped' && skipped,
		report.status === 'done' && report.count !== null && count(report.count, unit[0], unit[1]),
		usage?.model,
		usage && `${TOKENS.format(usage.inputTokens + usage.outputTokens)} tokens`,
		usage?.estimatedCostUsd != null && cost(usage.estimatedCostUsd)
	]);
}

export function joinParts(parts: (string | null | undefined | false)[]): string {
	return parts.filter(Boolean).join(SEPARATOR);
}

const DAY = new Intl.DateTimeFormat('en-GB', {
	day: 'numeric',
	month: 'short',
	year: 'numeric',
	timeZone: 'UTC'
});

/**
 * A calendar day for display. Accepts `YYYY-MM-DD` or an RFC 3339 time and
 * shows the day as written (no time zone shift for plain dates).
 */
export function formatDay(value: string | null | undefined): string {
	if (!value) return '';
	const day = /^\d{4}-\d{2}-\d{2}$/.test(value) ? `${value}T00:00:00Z` : value;
	const date = new Date(day);
	return Number.isNaN(date.getTime()) ? value : DAY.format(date);
}

const NUMBER = new Intl.NumberFormat('en-GB', { maximumFractionDigits: 2 });

/** A number with its unit, as stated: "215 points", "1,200 ms", "45%". */
export function withUnit(value: number, unit?: string | null): string {
	const number = NUMBER.format(value);
	if (!unit) return number;
	return unit === '%' ? `${number}%` : `${number} ${unit}`;
}
