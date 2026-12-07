<script lang="ts">
	import type { Diagram } from '#lib/api/types.ts';

	import ComparisonDiagram from './ComparisonDiagram.svelte';
	import GraphDiagram from './GraphDiagram.svelte';
	import MetricDiagram from './MetricDiagram.svelte';
	import TimelineDiagram from './TimelineDiagram.svelte';

	type Props = {
		diagram: Diagram;
		/** Where a node that stands for a card leads. */
		cardHref?: (cardId: string) => string;
		/** Accessible name when the diagram has no title of its own. */
		label: string;
	};

	let { diagram, cardHref, label }: Props = $props();
</script>

<!--
	Diagrams are data rendered by these components only (spec 5.7): no
	markup from the model is ever inserted.
-->
<div class="diagram">
	{#if diagram.title}<p class="title">{diagram.title}</p>{/if}
	{#if diagram.kind === 'flow' || diagram.kind === 'hierarchy'}
		<GraphDiagram
			nodes={diagram.nodes ?? []}
			edges={diagram.edges ?? []}
			{cardHref}
			label={diagram.title ?? label}
		/>
	{:else if diagram.kind === 'comparison'}
		<ComparisonDiagram columns={diagram.columns ?? []} rows={diagram.rows ?? []} />
	{:else if diagram.kind === 'timeline'}
		<TimelineDiagram events={diagram.events ?? []} />
	{:else if diagram.kind === 'metric'}
		<MetricDiagram metrics={diagram.metrics ?? []} />
	{/if}
</div>

<style>
	.diagram {
		display: grid;
		gap: var(--space-3);
	}

	.title {
		font-size: var(--text-xs);
		font-weight: 600;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--ink-faint);
	}
</style>
