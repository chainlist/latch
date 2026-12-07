import type { ChangeSummary } from '#lib/api/types.ts';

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
		summary.evidenceAdded && `${count(summary.evidenceAdded, 'excerpt')} added`,
		summary.linksAdded && count(summary.linksAdded, 'link')
	].filter(Boolean);
	return parts.length ? parts.join(SEPARATOR) : 'Nothing new to add';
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

/** A value with its unit, as stated: "215 points". */
export function withUnit(value: string, unit?: string): string {
	return unit ? `${value} ${unit}` : value;
}
