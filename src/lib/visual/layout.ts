/**
 * Deterministic layered layout for graph visuals (architecture, flow,
 * hierarchy, states; spec 5.7): the same visual always draws the same way.
 * Nodes go top to bottom by longest path from the sources; edges that would
 * point upwards (cycles) and loops are drawn around the side instead of
 * reversing the layout. Each group gets a column band of its own, so its
 * boundary never encloses a node outside it.
 *
 * Visuals are small (30 nodes at most), so clarity beats cleverness.
 */

import type { VisualEdge, VisualGroup, VisualNode } from '#lib/api/types.ts';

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
/** Space between a group's boundary and its nodes. */
export const GROUP_PADDING = 12;
/** Room for a group's label above its first row. */
export const GROUP_LABEL = 18;

export interface PlacedNode {
	node: VisualNode;
	x: number;
	y: number;
	width: number;
	height: number;
	lines: string[];
}

export interface PlacedEdge {
	edge: VisualEdge;
	path: string;
	labelX: number;
	labelY: number;
	/** Drawn around the side: same layer, pointing back up, or a loop. */
	side: boolean;
}

export interface PlacedGroup {
	group: VisualGroup;
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface GraphLayout {
	width: number;
	height: number;
	nodes: PlacedNode[];
	edges: PlacedEdge[];
	groups: PlacedGroup[];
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

/**
 * Column bands: one per group (`-1` for ungrouped nodes), ordered by where
 * the ordering put their members so that edges stay short.
 */
function bandOrder(layers: number[][], home: number[]): number[] {
	const sums = new Map<number, { total: number; count: number }>();
	for (const row of layers) {
		row.forEach((node, i) => {
			const key = home[node] ?? -1;
			const entry = sums.get(key) ?? { total: 0, count: 0 };
			entry.total += (i + 0.5) / row.length;
			entry.count += 1;
			sums.set(key, entry);
		});
	}
	const mean = (key: number) => {
		const entry = sums.get(key);
		return entry ? entry.total / entry.count : 0;
	};
	return [...sums.keys()].sort((a, b) => mean(a) - mean(b) || a - b);
}

export function layoutGraph(
	nodes: VisualNode[],
	edges: VisualEdge[],
	groups: VisualGroup[] = []
): GraphLayout {
	const index = new Map(nodes.map((node, i) => [node.id, i]));
	const kept = edges.filter((edge) => index.has(edge.source) && index.has(edge.target));
	const links = kept.map(
		(edge) => [index.get(edge.source), index.get(edge.target)] as [number, number]
	);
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

	// A node belongs to the first group that lists it.
	const drawn = groups.filter((group) => group.nodeIds.some((id) => index.has(id)));
	const home = nodes.map((node) => drawn.findIndex((group) => group.nodeIds.includes(node.id)));
	const grouped = drawn.length > 0;
	const bands = bandOrder(layers, home);
	const rowWidth = (count: number) => count * NODE_WIDTH + Math.max(0, count - 1) * GAP_X;
	const padding = (band: number) => (band >= 0 ? GROUP_PADDING : 0);
	const bandWidths = bands.map((band) => {
		const slots = Math.max(0, ...layers.map((row) => row.filter((n) => home[n] === band).length));
		return rowWidth(slots) + 2 * padding(band);
	});
	const bandsWidth = bandWidths.reduce((a, b) => a + b, 0) + Math.max(0, bands.length - 1) * GAP_X;
	const contentWidth = Math.max(NODE_WIDTH, bandsWidth);
	const bandStarts: number[] = [];
	let start = MARGIN + (contentWidth - bandsWidth) / 2;
	for (const width of bandWidths) {
		bandStarts.push(start);
		start += width + GAP_X;
	}

	const lines = nodes.map((node) => wrap(node.label));
	const heightOf = (node: number) => NODE_PADDING_Y * 2 + (lines[node]?.length ?? 1) * LINE_HEIGHT;
	const hasSide = links.some(([from, to], i) => !forward[i] || layerOf[from] === layerOf[to]);

	const placed: PlacedNode[] = new Array(nodes.length);
	let y = MARGIN + (grouped ? GROUP_PADDING + GROUP_LABEL : 0);
	for (const row of layers) {
		const rowHeight = Math.max(...row.map(heightOf));
		bands.forEach((band, b) => {
			const members = row.filter((node) => home[node] === band);
			const inner = (bandWidths[b] ?? 0) - 2 * padding(band);
			let x = (bandStarts[b] ?? MARGIN) + padding(band) + (inner - rowWidth(members.length)) / 2;
			for (const node of members) {
				const height = heightOf(node);
				placed[node] = {
					node: nodes[node] as VisualNode,
					x,
					y: y + (rowHeight - height) / 2,
					width: NODE_WIDTH,
					height,
					lines: lines[node] ?? []
				};
				x += NODE_WIDTH + GAP_X;
			}
		});
		y += rowHeight + GAP_Y;
	}

	const placedGroups = drawn.map((group): PlacedGroup => {
		const members = group.nodeIds
			.map((id) => placed[index.get(id) ?? -1])
			.filter((node): node is PlacedNode => node !== undefined);
		const left = Math.min(...members.map((m) => m.x)) - GROUP_PADDING;
		const top = Math.min(...members.map((m) => m.y)) - GROUP_PADDING - GROUP_LABEL;
		const right = Math.max(...members.map((m) => m.x + m.width)) + GROUP_PADDING;
		const bottom = Math.max(...members.map((m) => m.y + m.height)) + GROUP_PADDING;
		return { group, x: left, y: top, width: right - left, height: bottom - top };
	});

	const placedEdges = kept.map((edge, i): PlacedEdge => {
		const [fromIndex, toIndex] = links[i] as [number, number];
		const a = placed[fromIndex] as PlacedNode;
		const b = placed[toIndex] as PlacedNode;
		const side = !forward[i] || layerOf[fromIndex] === layerOf[toIndex];
		if (side) {
			// A loop leaves and re-enters the same side at different heights.
			const loop = fromIndex === toIndex;
			const sx = a.x + a.width;
			const sy = a.y + a.height * (loop ? 0.3 : 0.5);
			const tx = b.x + b.width;
			const ty = b.y + b.height * (loop ? 0.7 : 0.5);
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
		height: Math.max(y - GAP_Y + MARGIN + (grouped ? GROUP_PADDING : 0), MARGIN * 2),
		nodes: placed,
		edges: placedEdges,
		groups: placedGroups
	};
}
