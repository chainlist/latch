/**
 * Deterministic layered layout for `flow` and `hierarchy` diagrams
 * (spec 5.7): the same diagram always draws the same way. Nodes go top to
 * bottom by longest path from the sources; edges that would point upwards
 * (cycles) are drawn around the side instead of reversing the layout.
 *
 * Diagrams are small (24 nodes at most), so clarity beats cleverness.
 */

import type { DiagramEdge, DiagramNode } from '#lib/api/types.ts';

export const NODE_WIDTH = 168;
export const LINE_HEIGHT = 16;
export const NODE_PADDING_Y = 12;
export const MAX_CHARS_PER_LINE = 22;
export const MAX_LINES = 3;
export const GAP_X = 24;
export const GAP_Y = 48;
export const MARGIN = 8;
/** Where an edge label sits along a downward edge, from 0 (source) to 1 (target). */
export const LABEL_POSITION = 0.62;
/** Room on the right for edges drawn around the side. */
export const SIDE_LANE = 48;

export interface PlacedNode {
	node: DiagramNode;
	x: number;
	y: number;
	width: number;
	height: number;
	lines: string[];
}

export interface PlacedEdge {
	edge: DiagramEdge;
	path: string;
	labelX: number;
	labelY: number;
	/** Drawn around the side: same layer or pointing back up. */
	side: boolean;
}

export interface GraphLayout {
	width: number;
	height: number;
	nodes: PlacedNode[];
	edges: PlacedEdge[];
}

/** Word-wraps a label into at most `maxLines` lines, ending with an ellipsis if cut. */
export function wrap(label: string, maxChars = MAX_CHARS_PER_LINE, maxLines = MAX_LINES): string[] {
	const words = label.trim().split(/\s+/).filter(Boolean);
	const lines: string[] = [];
	let line = '';
	for (let word of words) {
		while (word.length > maxChars) {
			if (line) {
				lines.push(line);
				line = '';
			}
			lines.push(word.slice(0, maxChars));
			word = word.slice(maxChars);
		}
		const candidate = line ? `${line} ${word}` : word;
		if (candidate.length > maxChars && line) {
			lines.push(line);
			line = word;
		} else {
			line = candidate;
		}
	}
	if (line) lines.push(line);
	if (lines.length <= maxLines) return lines;
	const kept = lines.slice(0, maxLines);
	const last = kept[maxLines - 1] ?? '';
	kept[maxLines - 1] = `${last.slice(0, Math.max(0, maxChars - 1)).trimEnd()}…`;
	return kept;
}

/**
 * Splits edges into a forward set (an acyclic graph, kept in input order)
 * and the edges that close a cycle, found by depth-first search in node order.
 */
function forwardEdges(count: number, links: [number, number][]): boolean[] {
	const outgoing: number[][] = Array.from({ length: count }, () => []);
	links.forEach(([from], index) => outgoing[from]?.push(index));
	const state = new Array<0 | 1 | 2>(count).fill(0);
	const forward = new Array<boolean>(links.length).fill(true);
	const visit = (node: number) => {
		state[node] = 1;
		for (const index of outgoing[node] ?? []) {
			const [, to] = links[index] ?? [0, 0];
			if (state[to] === 1) forward[index] = false;
			else if (state[to] === 0) visit(to);
		}
		state[node] = 2;
	};
	for (let node = 0; node < count; node++) if (state[node] === 0) visit(node);
	return forward;
}

/** Longest-path layer of each node over the forward edges. */
function layering(count: number, links: [number, number][], forward: boolean[]): number[] {
	const layer = new Array<number>(count).fill(0);
	const indegree = new Array<number>(count).fill(0);
	const outgoing: number[][] = Array.from({ length: count }, () => []);
	links.forEach(([from, to], index) => {
		if (!forward[index] || from === to) return;
		outgoing[from]?.push(to);
		indegree[to] = (indegree[to] ?? 0) + 1;
	});
	const ready: number[] = [];
	for (let node = 0; node < count; node++) if (indegree[node] === 0) ready.push(node);
	while (ready.length) {
		ready.sort((a, b) => a - b);
		const node = ready.shift() as number;
		for (const next of outgoing[node] ?? []) {
			layer[next] = Math.max(layer[next] ?? 0, (layer[node] ?? 0) + 1);
			indegree[next] = (indegree[next] ?? 0) - 1;
			if (indegree[next] === 0) ready.push(next);
		}
	}
	return layer;
}

/** Orders each layer by the mean position of its neighbours in the previous one. */
function ordering(
	layers: number[][],
	neighbours: (node: number) => number[],
	downwards: boolean
): void {
	const position = new Map<number, number>();
	layers.forEach((nodes) => nodes.forEach((node, i) => position.set(node, i)));
	const sequence = downwards ? layers : [...layers].reverse();
	for (const nodes of sequence.slice(1)) {
		const key = new Map<number, number>();
		for (const node of nodes) {
			const placed = neighbours(node)
				.map((n) => position.get(n))
				.filter((p): p is number => p !== undefined);
			const own = position.get(node) ?? 0;
			key.set(node, placed.length ? placed.reduce((a, b) => a + b, 0) / placed.length : own);
		}
		nodes.sort((a, b) => (key.get(a) ?? 0) - (key.get(b) ?? 0) || a - b);
		nodes.forEach((node, i) => position.set(node, i));
	}
}

export function layoutGraph(nodes: DiagramNode[], edges: DiagramEdge[]): GraphLayout {
	const index = new Map(nodes.map((node, i) => [node.id, i]));
	const kept = edges.filter((edge) => index.has(edge.from) && index.has(edge.to));
	const links = kept.map((edge) => [index.get(edge.from), index.get(edge.to)] as [number, number]);
	const forward = forwardEdges(nodes.length, links);
	const layerOf = layering(nodes.length, links, forward);

	const layers: number[][] = [];
	layerOf.forEach((layer, node) => (layers[layer] ??= []).push(node));
	const parents = (node: number) =>
		links
			.filter(([from, to], i) => forward[i] && to === node && from !== node)
			.map(([from]) => from);
	const children = (node: number) =>
		links.filter(([from, to], i) => forward[i] && from === node && to !== node).map(([, to]) => to);
	ordering(layers, parents, true);
	ordering(layers, children, false);
	ordering(layers, parents, true);

	const lines = nodes.map((node) => wrap(node.label));
	const heightOf = (node: number) => NODE_PADDING_Y * 2 + (lines[node]?.length ?? 1) * LINE_HEIGHT;
	const rowWidth = (row: number[]) => row.length * NODE_WIDTH + Math.max(0, row.length - 1) * GAP_X;
	const contentWidth = Math.max(NODE_WIDTH, ...layers.map(rowWidth));
	const hasSide = links.some(([from, to], i) => !forward[i] || layerOf[from] === layerOf[to]);

	const placed: PlacedNode[] = new Array(nodes.length);
	let y = MARGIN;
	for (const row of layers) {
		const rowHeight = Math.max(...row.map(heightOf));
		let x = MARGIN + (contentWidth - rowWidth(row)) / 2;
		for (const node of row) {
			const height = heightOf(node);
			placed[node] = {
				node: nodes[node] as DiagramNode,
				x,
				y: y + (rowHeight - height) / 2,
				width: NODE_WIDTH,
				height,
				lines: lines[node] ?? []
			};
			x += NODE_WIDTH + GAP_X;
		}
		y += rowHeight + GAP_Y;
	}

	const placedEdges = kept.map((edge, i): PlacedEdge => {
		const [fromIndex, toIndex] = links[i] as [number, number];
		const a = placed[fromIndex] as PlacedNode;
		const b = placed[toIndex] as PlacedNode;
		const side = !forward[i] || layerOf[fromIndex] === layerOf[toIndex];
		if (side) {
			const sx = a.x + a.width;
			const sy = a.y + a.height / 2;
			const tx = b.x + b.width;
			const ty = b.y + b.height / 2;
			const bulge = Math.max(sx, tx) + SIDE_LANE - 8;
			return {
				edge,
				side,
				path: `M ${sx} ${sy} C ${bulge} ${sy}, ${bulge} ${ty}, ${tx} ${ty}`,
				labelX: bulge,
				labelY: (sy + ty) / 2
			};
		}
		const sx = a.x + a.width / 2;
		const sy = a.y + a.height;
		const tx = b.x + b.width / 2;
		const ty = b.y;
		const bend = (ty - sy) / 2;
		return {
			edge,
			side,
			path: `M ${sx} ${sy} C ${sx} ${sy + bend}, ${tx} ${ty - bend}, ${tx} ${ty}`,
			// Nearer the target, so labels of edges leaving one node spread apart.
			labelX: sx + (tx - sx) * LABEL_POSITION,
			labelY: sy + (ty - sy) * LABEL_POSITION
		};
	});

	return {
		width: MARGIN * 2 + contentWidth + (hasSide ? SIDE_LANE : 0),
		height: Math.max(y - GAP_Y + MARGIN, MARGIN * 2),
		nodes: placed,
		edges: placedEdges
	};
}
