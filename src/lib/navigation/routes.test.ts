import { describe, expect, it } from 'vitest';

import {
	cardHref,
	focusedCard,
	locationHref,
	locationOf,
	mapHref,
	placeHref,
	subjectHref,
	withFocusedCard,
	zoneHref,
	zoomLevel
} from './routes.ts';

const url = (path: string) => new URL(path, 'http://vestige.localhost');

describe('routes', () => {
	it('builds one URL per level', () => {
		expect(mapHref()).toBe('/');
		expect(subjectHref('s1')).toBe('/subjects/s1');
		expect(zoneHref('s1', 'z1')).toBe('/subjects/s1/zones/z1');
		expect(zoneHref('s1', 'z1', 'c1')).toBe('/subjects/s1/zones/z1?card=c1');
		expect(cardHref('c 1')).toBe('/cards/c%201');
	});

	it('links a card to its place', () => {
		const place = {
			subjectId: 's1',
			subjectTitle: 'S',
			colorKey: 'blue',
			zoneId: 'z1',
			zoneTitle: 'Z'
		};
		expect(placeHref(place, 'c1')).toBe('/subjects/s1/zones/z1?card=c1');
	});

	it('reads and changes the focused card', () => {
		const zone = url('/subjects/s1/zones/z1?card=c1');
		expect(focusedCard(zone)).toBe('c1');
		expect(withFocusedCard(zone, null)).toBe('/subjects/s1/zones/z1');
		expect(withFocusedCard(zone, 'c2')).toBe('/subjects/s1/zones/z1?card=c2');
	});

	it('round-trips a location', () => {
		const zone = url('/subjects/s1/zones/z1?card=c1');
		const location = locationOf({ subjectId: 's1', zoneId: 'z1' }, zone);
		expect(location).toEqual({ subjectId: 's1', zoneId: 'z1', cardId: 'c1' });
		expect(locationHref(location)).toBe('/subjects/s1/zones/z1?card=c1');
		expect(locationHref({ subjectId: 's1' })).toBe('/subjects/s1');
		expect(locationHref({})).toBe('/');
	});

	it('ignores a card parameter outside a zone', () => {
		expect(locationOf({ subjectId: 's1' }, url('/subjects/s1?card=c1')).cardId).toBeNull();
	});

	it('knows the zoom level of a URL', () => {
		expect(zoomLevel(url('/'))).toBe(1);
		expect(zoomLevel(url('/subjects/s1'))).toBe(2);
		expect(zoomLevel(url('/subjects/s1/zones/z1'))).toBe(3);
		expect(zoomLevel(url('/subjects/s1/zones/z1?card=c1'))).toBe(4);
	});
});
