import { describe, expect, it } from 'vitest';

import type { ChangeSummary } from '#lib/api/types.ts';

import { changeSummary, count, formatDay, joinParts, withUnit } from './format.ts';

const none: ChangeSummary = {
	subjectsCreated: 0,
	zonesCreated: 0,
	cardsCreated: 0,
	cardsUpdated: 0,
	evidenceAdded: 0,
	linksAdded: 0,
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
		expect(changeSummary(none)).toBe('Nothing new to add');
	});

	it('shows days without shifting them', () => {
		expect(formatDay('2026-11-19')).toBe('19 Nov 2026');
		expect(formatDay('2026-12-01T23:30:00.000Z')).toBe('1 Dec 2026');
		expect(formatDay(null)).toBe('');
		expect(formatDay('soon')).toBe('soon');
	});

	it('joins only present parts', () => {
		expect(joinParts(['a', null, false, 'b'])).toBe('a · b');
		expect(withUnit('215', 'points')).toBe('215 points');
		expect(withUnit('unknown')).toBe('unknown');
	});
});
