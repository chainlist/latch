<script lang="ts">
	import type { VisualCard, VisualView } from '#lib/api/types.ts';
	import { withUnit } from '#lib/domain/format.ts';

	import { linkedCard } from './data.ts';

	type Props = {
		visual: VisualView;
		cardHref: (card: VisualCard) => string;
	};

	let { visual, cardHref }: Props = $props();
</script>

<ol class="timeline">
	{#each visual.data as datum, i (i)}
		{@const card = linkedCard(datum.knowledgeRefs, visual)}
		<li>
			<span class="dot" aria-hidden="true"></span>
			<div>
				<div class="head">
					<strong>
						{#if card}<a href={cardHref(card)} title="Open card: {card.title}">
								{datum.label}
							</a>{:else}{datum.label}{/if}
					</strong>
					{#if datum.date}<span class="meta">{datum.date}</span>{/if}
					{#if datum.series}<span class="meta">{datum.series}</span>{/if}
					{#if datum.value !== null}
						<span class="value">{withUnit(datum.value, datum.unit)}</span>
					{/if}
				</div>
				{#if datum.text}<p>{datum.text}</p>{/if}
			</div>
		</li>
	{/each}
</ol>

<style>
	.timeline {
		position: relative;
		margin: 0;
		padding: 0 0 0 var(--space-5);
		list-style: none;
	}

	.timeline::before {
		content: '';
		position: absolute;
		top: 8px;
		bottom: 8px;
		left: 5px;
		width: 2px;
		border-radius: 1px;
		background: var(--subject-line, var(--line));
	}

	li {
		position: relative;
		padding: var(--space-1) 0 var(--space-3);
	}

	li:last-child {
		padding-bottom: 0;
	}

	.dot {
		position: absolute;
		top: 9px;
		left: calc(-1 * var(--space-5) + 1px);
		width: 10px;
		height: 10px;
		border-radius: 50%;
		background: var(--surface);
		border: 2px solid var(--subject-stroke, var(--ink-faint));
	}

	.head {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-2);
	}

	strong {
		font-weight: 600;
	}

	strong a {
		text-decoration: underline;
		text-decoration-color: var(--subject-line, var(--line-strong));
		text-underline-offset: 3px;
	}

	.value {
		font-size: var(--text-sm);
		font-variant-numeric: tabular-nums;
		color: var(--subject-title, var(--ink-soft));
		font-weight: 600;
	}

	p {
		margin-top: 2px;
		color: var(--ink-soft);
		font-size: var(--text-sm);
	}
</style>
