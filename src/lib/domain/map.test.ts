import { describe, expect, it } from 'vitest';

import type { MapView, SubjectTile } from '#lib/api/types.ts';

import { relatedSubjects } from './map.ts';

const tile = (id: string, colorKey: string): SubjectTile => ({
	id,
	title: id.toUpperCase(),
	description: null,
	colorKey,
	lastSourceDate: null,
	zones: [],
	zoneCount: 0
});

const map: MapView = {
	subjects: [tile('deal', 'blue'), tile('nnl', 'green'), tile('cpf', 'violet')],
	links: [{ fromId: 'nnl', toId: 'deal', kind: 'depends_on', inferred: true, rationale: 'Context' }]
};

describe('relatedSubjects', () => {
	it('reads a link from both ends', () => {
		expect(relatedSubjects(map, 'nnl')).toEqual([
			{
				id: 'deal',
				title: 'DEAL',
				colorKey: 'blue',
				kind: 'depends_on',
				inferred: true,
				rationale: 'Context',
				outgoing: true
			}
		]);
		expect(relatedSubjects(map, 'deal')[0]).toMatchObject({ id: 'nnl', outgoing: false });
	});

	it('returns nothing for an unlinked subject', () => {
		expect(relatedSubjects(map, 'cpf')).toEqual([]);
	});
});
