import { describe, expect, it } from 'vitest';

import type { VisualDatum, VisualType, VisualView } from '#lib/api/types.ts';

import { comparisonTable, datumText, isGraph, linkedCard, metricShare } from './data.ts';

const datum = (fields: Partial<VisualDatum> & { label: string }): VisualDatum => ({
	series: null,
	value: null,
	unit: null,
	date: null,
	text: null,
	knowledgeRefs: [],
	...fields
});

describe('isGraph', () => {
	it('tells graph visuals from data visuals', () => {
		const graphs: VisualType[] = ['architecture', 'flow', 'hierarchy', 'state_machine'];
		const data: VisualType[] = ['comparison', 'timeline', 'metric'];
		expect(graphs.every(isGraph)).toBe(true);
		expect(data.some(isGraph)).toBe(false);
	});
});

describe('datumText', () => {
	it('states the value with its unit, then the text', () => {
		expect(datumText(datum({ label: 'Max', value: 215, unit: 'points' }))).toBe('215 points');
		expect(datumText(datum({ label: 'Max', value: 215, text: 'not shared' }))).toBe(
			'215 · not shared'
		);
		expect(datumText(datum({ label: 'Max' }))).toBe('');
	});
});

describe('comparisonTable', () => {
	it('puts one label per row and one series per column', () => {
		const table = comparisonTable([
			datum({ label: 'Option A', series: 'Cost', text: 'Low', knowledgeRefs: ['c1'] }),
			datum({ label: 'Option A', series: 'Risk', text: 'High' }),
			datum({ label: 'Option B', series: 'Risk', text: 'Low', knowledgeRefs: ['c2'] })
		]);
		expect(table.columns).toEqual(['Cost', 'Risk']);
		expect(table.rows).toEqual([
			{ label: 'Option A', cells: ['Low', 'High'], refs: ['c1'] },
			{ label: 'Option B', cells: ['', 'Low'], refs: ['c2'] }
		]);
	});

	it('has no headings when no series is named', () => {
		const table = comparisonTable([datum({ label: 'Blue', text: 'Readable' })]);
		expect(table.columns).toEqual([]);
		expect(table.rows[0]?.cells).toEqual(['Readable']);
	});
});

describe('metricShare', () => {
	it('scales rows only against rows of the same unit', () => {
		const data = [
			datum({ label: 'A', value: 215, unit: 'points' }),
			datum({ label: 'B', value: 186, unit: 'points' }),
			datum({ label: 'C', value: 3, unit: 'weeks' }),
			datum({ label: 'D', text: 'Not shared' })
		];
		expect(metricShare(data[0]!, data)).toBe(1);
		expect(metricShare(data[1]!, data)).toBeCloseTo(186 / 215);
		expect(metricShare(data[2]!, data)).toBe(1);
		expect(metricShare(data[3]!, data)).toBeNull();
	});
});

describe('linkedCard', () => {
	it('skips references to cards that no longer exist', () => {
		const card = {
			id: 'c2',
			type: 'fact' as const,
			title: 'Kept',
			epistemicStatus: 'reported' as const,
			zoneId: 'z',
			subjectId: 's'
		};
		const visual = { cards: [card] } as unknown as VisualView;
		expect(linkedCard(['gone', 'c2'], visual)).toBe(card);
		expect(linkedCard(['gone'], visual)).toBeUndefined();
	});
});
