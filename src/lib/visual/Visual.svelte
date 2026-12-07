<script lang="ts">
	import type { VisualCard, VisualView } from '#lib/api/types.ts';
	import { count } from '#lib/domain/format.ts';
	import { VISUAL_STATES, VISUAL_TYPES } from '#lib/domain/labels.ts';
	import { zoneHref } from '#lib/navigation/routes.ts';
	import TypeIcon from '#lib/ui/TypeIcon.svelte';

	import ComparisonVisual from './ComparisonVisual.svelte';
	import GraphVisual from './GraphVisual.svelte';
	import MetricVisual from './MetricVisual.svelte';
	import TimelineVisual from './TimelineVisual.svelte';

	type Props = {
		visual: VisualView;
		/** Where an element that stands for a card leads; its primary place by default. */
		cardHref?: (card: VisualCard) => string;
	};

	const primaryPlace = (card: VisualCard) => zoneHref(card.subjectId, card.zoneId, card.id);
	let { visual, cardHref = primaryPlace }: Props = $props();
	const stateLabel = $derived(VISUAL_STATES[visual.state]);
	const inferred = $derived(visual.edges.some((edge) => edge.inferred));
</script>

<!--
	Visuals are data drawn by these components only (spec 5.7): no markup
	or layout from the model is ever inserted.
-->
<article class="visual">
	<header>
		<h3>{visual.title}</h3>
		<span class="tags">
			<span class="tag">{VISUAL_TYPES[visual.type]}</span>
			{#if stateLabel}<span class="tag state">{stateLabel}</span>{/if}
			{#if visual.conceptual}
				<span class="tag" title="A way to think about it, not a literal map">Conceptual</span>
			{/if}
		</span>
	</header>

	{#if visual.type === 'comparison'}
		<ComparisonVisual {visual} {cardHref} />
	{:else if visual.type === 'timeline'}
		<TimelineVisual {visual} {cardHref} />
	{:else if visual.type === 'metric'}
		<MetricVisual {visual} {cardHref} />
	{:else}
		<GraphVisual {visual} {cardHref} />
	{/if}

	<footer>
		{#if inferred}
			<p class="meta">Dashed links are inferred: no source states them.</p>
		{/if}
		{#if visual.cards.length}
			<details>
				<summary class="meta">Drawn from {count(visual.cards.length, 'card')}</summary>
				<ul>
					{#each visual.cards as card (card.id)}
						<li>
							<a href={cardHref(card)}>
								<TypeIcon type={card.type} size={14} />
								<span>{card.title}</span>
							</a>
						</li>
					{/each}
				</ul>
			</details>
		{/if}
	</footer>
</article>

<style>
	.visual {
		display: grid;
		gap: var(--space-3);
		align-content: start;
		min-width: 0;
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-2);
	}

	h3 {
		font-size: var(--text-md);
		font-weight: 600;
	}

	.tags {
		display: inline-flex;
		flex-wrap: wrap;
		gap: var(--space-1);
	}

	.tag {
		padding: 0 var(--space-2);
		border: 1px solid var(--subject-line, var(--line));
		border-radius: 999px;
		color: var(--subject-title, var(--ink-soft));
		font-size: var(--text-xs);
		font-weight: 560;
		line-height: 18px;
		white-space: nowrap;
	}

	.tag.state {
		border-style: dashed;
	}

	footer {
		display: grid;
		gap: var(--space-1);
	}

	summary {
		cursor: pointer;
		width: fit-content;
	}

	ul {
		display: grid;
		gap: var(--space-1);
		margin: var(--space-2) 0 0;
		padding: 0;
		list-style: none;
	}

	ul a {
		display: inline-flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-sm);
	}

	ul a:hover span {
		text-decoration: underline;
		text-underline-offset: 3px;
	}
</style>
