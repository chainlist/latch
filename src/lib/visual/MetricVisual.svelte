<script lang="ts">
	import type { VisualCard, VisualView } from '#lib/api/types.ts';
	import { joinParts } from '#lib/domain/format.ts';

	import { datumText, linkedCard, metricShare } from './data.ts';

	type Props = {
		visual: VisualView;
		cardHref: (card: VisualCard) => string;
	};

	let { visual, cardHref }: Props = $props();
</script>

<dl class="metrics">
	{#each visual.data as datum, i (i)}
		{@const card = linkedCard(datum.knowledgeRefs, visual)}
		{@const share = metricShare(datum, visual.data)}
		{@const label = joinParts([datum.label, datum.series, datum.date])}
		<div class="metric">
			<dt>
				{#if card}<a href={cardHref(card)} title="Open card: {card.title}">
						{label}
					</a>{:else}{label}{/if}
			</dt>
			<dd>
				{#if share !== null}
					<span class="bar" aria-hidden="true"><span style:width="{share * 100}%"></span></span>
				{/if}
				<span class="value" class:alone={share === null}>{datumText(datum)}</span>
			</dd>
		</div>
	{/each}
</dl>

<style>
	.metrics {
		display: grid;
		gap: var(--space-3);
		margin: 0;
	}

	dt {
		font-size: var(--text-sm);
		font-weight: 560;
	}

	dt a {
		text-decoration: underline;
		text-decoration-color: var(--subject-line, var(--line-strong));
		text-underline-offset: 3px;
	}

	dd {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		margin: var(--space-1) 0 0;
	}

	.bar {
		flex: 1;
		height: 8px;
		border-radius: 4px;
		background: var(--surface-muted);
		overflow: hidden;
	}

	.bar span {
		display: block;
		height: 100%;
		border-radius: 4px;
		background: var(--subject-stroke, var(--ink-faint));
	}

	.value {
		min-width: 72px;
		text-align: right;
		font-size: var(--text-sm);
		font-variant-numeric: tabular-nums;
		color: var(--ink-soft);
	}

	.value.alone {
		text-align: left;
	}
</style>
