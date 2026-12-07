import { describe, expect, it } from 'vitest';

import type { VisualEdge, VisualGroup, VisualNode } from '#lib/api/types.ts';

import { layoutGraph, MAX_CHARS_PER_LINE, NODE_WIDTH, wrap } from './layout.ts';

const nodes = (...ids: string[]): VisualNode[] =>
	ids.map((id) => ({ id, label: id, knowledgeRefs: [] }));
const edge = (source: string, target: string): VisualEdge => ({
	source,
	target,
	label: null,
	directed: true,
	inferred: false,
	knowledgeRefs: []
});
const group = (id: string, ...nodeIds: string[]): VisualGroup => ({
	id,
	label: id,
	nodeIds,
	knowledgeRefs: []
});

describe('wrap', () => {
	it('keeps short labels on one line', () => {
		expect(wrap('Deal update')).toEqual(['Deal update']);
	});

	it('wraps words and cuts long labels with an ellipsis', () => {
		const lines = wrap('Core data updates must stay inside one transaction at all times', 16, 2);
		expect(lines).toHaveLength(2);
		expect(lines.every((line) => line.length <= 16)).toBe(true);
		expect(lines[1]?.endsWith('…')).toBe(true);
	});

	it('splits a single overlong word', () => {
		const lines = wrap('x'.repeat(MAX_CHARS_PER_LINE + 5));
		expect(lines[0]).toHaveLength(MAX_CHARS_PER_LINE);
		expect(lines[1]).toHaveLength(5);
	});
});

describe('layoutGraph', () => {
	it('puts each step below the previous one', () => {
		const layout = layoutGraph(nodes('a', 'b', 'c'), [edge('a', 'b'), edge('b', 'c')]);
		const [a, b, c] = layout.nodes;
		expect(a!.y).toBeLessThan(b!.y);
		expect(b!.y).toBeLessThan(c!.y);
		expect(layout.edges.every((e) => !e.side)).toBe(true);
	});

	it('uses the longest path for a node with several parents', () => {
		const layout = layoutGraph(nodes('a', 'b', 'c'), [
			edge('a', 'b'),
			edge('b', 'c'),
			edge('a', 'c')
		]);
		expect(layout.nodes[2]!.y).toBeGreaterThan(layout.nodes[1]!.y);
	});

	it('survives cycles and draws the closing edge on the side', () => {
		const layout = layoutGraph(nodes('a', 'b'), [edge('a', 'b'), edge('b', 'a')]);
		expect(layout.nodes[0]!.y).toBeLessThan(layout.nodes[1]!.y);
		expect(layout.edges.map((e) => e.side)).toEqual([false, true]);
	});

	it('draws a loop as a visible arc on the side', () => {
		const layout = layoutGraph(nodes('idle'), [edge('idle', 'idle')]);
		const [loop] = layout.edges;
		expect(loop!.side).toBe(true);
		const ys = [...loop!.path.matchAll(/-?\d+(\.\d+)?/g)].map((m) => Number(m[0]));
		expect(ys[1]).not.toBe(ys[7]);
	});

	it('never overlaps nodes of the same layer', () => {
		const layout = layoutGraph(nodes('root', 'a', 'b', 'c'), [
			edge('root', 'a'),
			edge('root', 'b'),
			edge('root', 'c')
		]);
		const row = layout.nodes.slice(1).sort((p, q) => p.x - q.x);
		for (let i = 1; i < row.length; i++) {
			expect(row[i]!.x).toBeGreaterThanOrEqual(row[i - 1]!.x + NODE_WIDTH);
		}
		expect(layout.width).toBeGreaterThanOrEqual(3 * NODE_WIDTH);
	});

	it('is deterministic and ignores edges to unknown nodes', () => {
		const all = nodes('a', 'b', 'c');
		const links = [edge('a', 'c'), edge('a', 'b'), edge('a', 'zzz')];
		const first = layoutGraph(all, links);
		expect(layoutGraph(all, links)).toEqual(first);
		expect(first.edges).toHaveLength(2);
	});

	it('encloses exactly the members of a group', () => {
		// b and d are in the group, c is not: they share a layer with it.
		const layout = layoutGraph(
			nodes('a', 'b', 'c', 'd'),
			[edge('a', 'b'), edge('a', 'c'), edge('b', 'd'), edge('c', 'd')],
			[group('tx', 'b', 'd'), group('empty', 'zzz')]
		);
		expect(layout.groups).toHaveLength(1);
		const box = layout.groups[0]!;
		const inside = (n: { x: number; y: number; width: number; height: number }) =>
			n.x >= box.x &&
			n.x + n.width <= box.x + box.width &&
			n.y >= box.y &&
			n.y + n.height <= box.y + box.height;
		const [a, b, c, d] = layout.nodes;
		expect(inside(b!) && inside(d!)).toBe(true);
		expect(inside(a!) || inside(c!)).toBe(false);
		// Its label fits above its first row, inside the drawing.
		expect(box.y).toBeGreaterThanOrEqual(0);
	});

	it('lays out an ungrouped graph as before', () => {
		const all = nodes('a', 'b', 'c');
		const links = [edge('a', 'b'), edge('a', 'c')];
		const plain = layoutGraph(all, links);
		expect(layoutGraph(all, links, [])).toEqual(plain);
		expect(plain.groups).toEqual([]);
	});
});
