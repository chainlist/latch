<script lang="ts">
	import type { DiagramEdge, DiagramNode } from '#lib/api/types.ts';

	import { layoutGraph, LINE_HEIGHT, NODE_PADDING_Y } from './layout.ts';

	type Props = {
		nodes: DiagramNode[];
		edges: DiagramEdge[];
		/** Where a node that stands for a card leads. */
		cardHref?: (cardId: string) => string;
		label: string;
	};

	let { nodes, edges, cardHref, label }: Props = $props();
	const layout = $derived(layoutGraph(nodes, edges));
	const markerId = $props.id();
	/** Below this the diagram scrolls instead of shrinking its text further. */
	const MIN_READABLE_WIDTH = 480;
</script>

<figure class="graph">
	<svg
		viewBox="0 0 {layout.width} {layout.height}"
		role="img"
		aria-label={label}
		style:max-width="{layout.width}px"
		style:min-width="{Math.min(layout.width, MIN_READABLE_WIDTH)}px"
	>
		<defs>
			<marker
				id="arrow-{markerId}"
				viewBox="0 0 10 10"
				refX="9"
				refY="5"
				markerWidth="7"
				markerHeight="7"
				orient="auto-start-reverse"
			>
				<path d="M 0 0 L 10 5 L 0 10 z" class="arrowhead" />
			</marker>
		</defs>

		{#each layout.edges as placed, i (i)}
			<path
				d={placed.path}
				class="edge"
				class:inferred={placed.edge.inferred}
				marker-end="url(#arrow-{markerId})"
			/>
		{/each}

		{#each layout.nodes as placed (placed.node.id)}
			{@const node = placed.node}
			{@const href = node.cardRef && cardHref ? cardHref(node.cardRef) : undefined}
			{#snippet box()}
				<rect
					x={placed.x}
					y={placed.y}
					width={placed.width}
					height={placed.height}
					rx="8"
					class="node tone-{node.tone ?? 'neutral'}"
					class:inferred={node.inferred}
					class:linked={!!href}
				/>
				<text
					x={placed.x + placed.width / 2}
					y={placed.y + NODE_PADDING_Y + LINE_HEIGHT / 2}
					class="label"
				>
					{#each placed.lines as line, n (n)}
						<tspan x={placed.x + placed.width / 2} dy={n === 0 ? 0 : LINE_HEIGHT}>{line}</tspan>
					{/each}
				</text>
			{/snippet}
			{#if href}
				<a {href} aria-label="Open card: {node.label}">{@render box()}</a>
			{:else}
				<g>{@render box()}</g>
			{/if}
		{/each}

		{#each layout.edges as placed, i (i)}
			{#if placed.edge.label || placed.edge.inferred}
				{@const text = placed.edge.label ?? 'inferred'}
				<g class="edge-label" transform="translate({placed.labelX} {placed.labelY})">
					<rect
						x={-(text.length * 3.2 + 6)}
						y="-9"
						width={text.length * 6.4 + 12}
						height="18"
						rx="9"
					/>
					<text>{text}</text>
				</g>
			{/if}
		{/each}
	</svg>
</figure>

<style>
	.graph {
		margin: 0;
		overflow-x: auto;
	}

	svg {
		display: block;
		width: 100%;
		height: auto;
		margin: 0 auto;
		font-family: var(--font-sans);
	}

	.edge {
		fill: none;
		stroke: color-mix(in srgb, var(--subject-stroke, var(--ink-faint)) 70%, var(--ink-faint));
		stroke-width: 1.5;
	}

	.edge.inferred {
		stroke-dasharray: 5 4;
	}

	.arrowhead {
		fill: color-mix(in srgb, var(--subject-stroke, var(--ink-faint)) 70%, var(--ink-faint));
	}

	.node {
		fill: var(--surface);
		stroke: var(--subject-line, var(--line-strong));
		stroke-width: 1.25;
	}

	.node.tone-accent {
		fill: var(--subject-fill, var(--surface-muted));
		stroke: var(--subject-stroke, var(--ink-faint));
	}
	.node.tone-positive {
		stroke: var(--state-agreed);
	}
	.node.tone-warning {
		stroke: var(--state-unresolved);
	}
	.node.tone-muted {
		fill: var(--surface-muted);
	}
	.node.inferred {
		stroke-dasharray: 5 4;
	}

	a .node.linked {
		cursor: pointer;
	}
	a:hover .node.linked,
	a:focus-visible .node.linked {
		stroke: var(--subject-stroke, var(--focus));
		stroke-width: 2;
	}
	a:focus-visible {
		outline: none;
	}

	.label {
		fill: var(--subject-ink, var(--ink));
		font-size: 12.5px;
		font-weight: 520;
		text-anchor: middle;
		dominant-baseline: central;
	}

	.edge-label rect {
		fill: var(--bg);
		stroke: var(--line);
	}

	.edge-label text {
		fill: var(--ink-soft);
		font-size: 11px;
		text-anchor: middle;
		dominant-baseline: central;
	}
</style>
