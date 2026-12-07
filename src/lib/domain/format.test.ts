import { describe, expect, it } from 'vitest';

import type { ChangeSummary, RunUsage, StepReport } from '#lib/api/types.ts';

import {
	changeSummary,
	cost,
	count,
	coverageSummary,
	formatDay,
	joinParts,
	stepSummary,
	stepTitle,
	usageSummary,
	withUnit
} from './format.ts';

const none: ChangeSummary = {
	subjectsCreated: 0,
	zonesCreated: 0,
	cardsCreated: 0,
	cardsUpdated: 0,
	evidenceAdded: 0,
	linksAdded: 0,
	cardsMoved: 0,
	visualsCreated: 0,
	visualsUpdated: 0,
	subjectIds: []
};

describe('format', () => {
	it('counts with plurals', () => {
		expect(count(1, 'card')).toBe('1 card');
		expect(count(2, 'card')).toBe('2 cards');
		expect(count(0, 'query', 'queries')).toBe('0 queries');
	});

	it('summarizes an integration like the specification', () => {
		const created = { ...none, subjectsCreated: 1, zonesCreated: 6, cardsCreated: 14 };
		expect(changeSummary(created)).toBe('1 subject created · 6 zones · 14 cards');
		expect(changeSummary({ ...none, cardsUpdated: 1, evidenceAdded: 6 })).toBe(
			'1 card updated · 6 excerpts added'
		);
		expect(changeSummary({ ...none, cardsMoved: 2 })).toBe('2 cards moved');
		expect(changeSummary({ ...none, visualsCreated: 2, visualsUpdated: 1 })).toBe(
			'2 visuals · 1 visual updated'
		);
		expect(changeSummary(none)).toBe('Nothing new to add');
	});

	it('says where the knowledge of a source went', () => {
		const counts = { created: 3, integrated: 0, alreadyKnown: 1, ignored: 1 };
		expect(coverageSummary(counts)).toBe('3 new · 1 already known · 1 left out');
		expect(coverageSummary({ created: 0, integrated: 2, alreadyKnown: 0, ignored: 0 })).toBe(
			'2 added to existing cards'
		);
		expect(coverageSummary({ created: 0, integrated: 0, alreadyKnown: 0, ignored: 0 })).toBe('');
	});

	it('says what a run consumed and cost', () => {
		const usage: RunUsage = {
			model: 'gpt-6.2-sol',
			inputTokens: 18240,
			cachedInputTokens: 4000,
			outputTokens: 2950,
			reasoningTokens: 1100,
			estimatedCostUsd: 0.0661
		};
		expect(usageSummary(usage)).toBe(
			'18,240 tokens in (4,000 cached) · 2,950 out (1,100 reasoning) · about $0.07'
		);
		const plain = { ...usage, cachedInputTokens: 0, reasoningTokens: 0, estimatedCostUsd: 0.004 };
		expect(usageSummary(plain)).toBe('18,240 tokens in · 2,950 out · about $0.004');
		expect(usageSummary({ ...usage, model: 'other', estimatedCostUsd: null })).toContain(
			'no price known for other'
		);
		expect(usageSummary(null)).toBe('');
	});

	it('shows small costs to a tenth of a cent', () => {
		expect(cost(0.0661)).toBe('about $0.07');
		expect(cost(0.0019)).toBe('about $0.002');
		expect(cost(0.0004)).toBe('under $0.001');
	});

	it('traces each step of a run', () => {
		const step: StepReport = {
			step: 'extraction',
			status: 'running',
			count: null,
			usage: null,
			error: null
		};
		expect(stepTitle(step)).toBe('Extracting knowledge…');
		expect(stepSummary(step)).toBe('');
		const usage: RunUsage = {
			model: 'gpt-6-luna',
			inputTokens: 4000,
			cachedInputTokens: 0,
			outputTokens: 3000,
			reasoningTokens: 500,
			estimatedCostUsd: 0.0019
		};
		const done = { ...step, status: 'done' as const, count: 12, usage };
		expect(stepTitle(done)).toBe('Extracting knowledge');
		expect(stepSummary(done)).toBe('12 units found · gpt-6-luna · 7,000 tokens · about $0.002');
		const skipped: StepReport = { ...step, step: 'visuals', status: 'skipped' };
		expect(stepTitle(skipped)).toBe('Updating visuals');
		expect(stepSummary(skipped)).toBe('Skipped · no zone changed');
		const failed = { ...step, step: 'integration' as const, status: 'failed' as const, usage };
		expect(stepSummary(failed)).toBe('Failed · gpt-6-luna · 7,000 tokens · about $0.002');
		expect(stepSummary({ ...failed, usage: null })).toBe('Failed');
	});

	it('shows days without shifting them', () => {
		expect(formatDay('2026-11-19')).toBe('19 Nov 2026');
		expect(formatDay('2026-12-01T23:30:00.000Z')).toBe('1 Dec 2026');
		expect(formatDay(null)).toBe('');
		expect(formatDay('soon')).toBe('soon');
	});

	it('joins only present parts', () => {
		expect(joinParts(['a', null, false, 'b'])).toBe('a · b');
		expect(withUnit(215, 'points')).toBe('215 points');
		expect(withUnit(1200.456, 'ms')).toBe('1,200.46 ms');
		expect(withUnit(45, '%')).toBe('45%');
		expect(withUnit(7)).toBe('7');
	});
});
