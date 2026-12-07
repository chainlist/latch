/**
 * How data visuals (comparison, timeline, metric) read their rows. A row
 * states only what the source supports: a value, a unit, a date, a text.
 */

import type { VisualCard, VisualDatum, VisualType, VisualView } from '#lib/api/types.ts';
import { withUnit } from '#lib/domain/format.ts';

const DATA_TYPES: VisualType[] = ['comparison', 'timeline', 'metric'];

/** Graph types draw nodes and edges; the others draw rows of data. */
export function isGraph(type: VisualType): boolean {
	return !DATA_TYPES.includes(type);
}

/** What a row says, in reading order: "215 points · above target". */
export function datumText(datum: VisualDatum): string {
	return [datum.value !== null ? withUnit(datum.value, datum.unit) : null, datum.text]
		.filter(Boolean)
		.join(' · ');
}

export interface ComparisonTable {
	/** Column headings; empty when the rows name no series. */
	columns: string[];
	rows: { label: string; cells: string[]; refs: string[] }[];
}

/**
 * Lays comparison rows out as a table: one row per label, one column per
 * series, in the order they first appear.
 */
export function comparisonTable(data: VisualDatum[]): ComparisonTable {
	const columns: string[] = [];
	for (const datum of data) {
		const column = datum.series ?? '';
		if (!columns.includes(column)) columns.push(column);
	}
	const rows: ComparisonTable['rows'] = [];
	for (const datum of data) {
		let row = rows.find((r) => r.label === datum.label);
		if (!row) {
			row = { label: datum.label, cells: columns.map(() => ''), refs: [] };
			rows.push(row);
		}
		const column = columns.indexOf(datum.series ?? '');
		const text = datumText(datum);
		row.cells[column] = row.cells[column] ? `${row.cells[column]} · ${text}` : text;
		row.refs.push(...datum.knowledgeRefs);
	}
	return { columns: columns.every((c) => c === '') ? [] : columns, rows };
}

/**
 * The bar length of a metric row, from 0 to 1. Rows share a scale only with
 * rows of the same unit, so unlike figures are never compared by length.
 */
export function metricShare(datum: VisualDatum, data: VisualDatum[]): number | null {
	if (datum.value === null) return null;
	const peers = data.filter((d) => d.value !== null && d.unit === datum.unit);
	const scale = Math.max(...peers.map((d) => Math.abs(d.value ?? 0)));
	return scale > 0 ? Math.min(1, Math.abs(datum.value) / scale) : 0;
}

/** The first card a visual element refers to that still exists. */
export function linkedCard(refs: string[], visual: VisualView): VisualCard | undefined {
	for (const ref of refs) {
		const card = visual.cards.find((c) => c.id === ref);
		if (card) return card;
	}
	return undefined;
}
