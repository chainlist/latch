/**
 * Every in-app URL is built here, so the route layout lives in one place.
 *
 *   /                                       level 1, global map
 *   /subjects/:subjectId                    level 2, subject overview
 *   /subjects/:subjectId/zones/:zoneId      level 3, zone detail
 *        ?card=:cardId                      level 4, card focus panel
 *   /cards/:cardId                          a card's canonical place
 */

import type { Location, Place } from '#lib/api/types.ts';

const CARD_PARAM = 'card';

/** What the helpers read from a URL; `page.url` (read-only) qualifies. */
export type PageUrl = Pick<URL, 'pathname' | 'search'> & {
	readonly searchParams: Pick<URLSearchParams, 'get'>;
};

const segment = (id: string) => encodeURIComponent(id);

export function mapHref(): string {
	return '/';
}

export function subjectHref(subjectId: string): string {
	return `/subjects/${segment(subjectId)}`;
}

export function zoneHref(subjectId: string, zoneId: string, cardId?: string | null): string {
	const path = `${subjectHref(subjectId)}/zones/${segment(zoneId)}`;
	return cardId ? `${path}?${CARD_PARAM}=${segment(cardId)}` : path;
}

/** A card in its zone; the card opens in the focus panel. */
export function placeHref(place: Place, cardId?: string | null): string {
	return zoneHref(place.subjectId, place.zoneId, cardId);
}

/** Resolves to the card's primary place, wherever the link is shown. */
export function cardHref(cardId: string): string {
	return `/cards/${segment(cardId)}`;
}

/** The card currently focused in a zone, if any. */
export function focusedCard(url: PageUrl): string | null {
	return url.searchParams.get(CARD_PARAM);
}

/** The same URL with another focused card, or none. */
export function withFocusedCard(url: PageUrl, cardId: string | null): string {
	const search = new URLSearchParams(url.search);
	if (cardId) search.set(CARD_PARAM, cardId);
	else search.delete(CARD_PARAM);
	const query = search.toString();
	return query ? `${url.pathname}?${query}` : url.pathname;
}

export function locationHref(location: Location): string {
	if (!location.subjectId) return mapHref();
	if (!location.zoneId) return subjectHref(location.subjectId);
	return zoneHref(location.subjectId, location.zoneId, location.cardId);
}

/** What a route shows, as a location to persist. */
export function locationOf(params: Partial<Record<string, string>>, url: PageUrl): Location {
	return {
		subjectId: params.subjectId ?? null,
		zoneId: params.zoneId ?? null,
		cardId: params.zoneId ? focusedCard(url) : null
	};
}

/** Semantic zoom level of a route: 1 map, 2 subject, 3 zone, 4 focused card. */
export function zoomLevel(url: PageUrl): number {
	const parts = url.pathname.split('/').filter(Boolean);
	if (parts[0] !== 'subjects' || parts.length < 2) return 1;
	if (parts[2] !== 'zones' || parts.length < 4) return 2;
	return focusedCard(url) ? 4 : 3;
}
