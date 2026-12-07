<script lang="ts">
	import type { VisualCard, VisualView } from '#lib/api/types.ts';

	import { comparisonTable, linkedCard } from './data.ts';

	type Props = {
		visual: VisualView;
		cardHref: (card: VisualCard) => string;
	};

	let { visual, cardHref }: Props = $props();
	const table = $derived(comparisonTable(visual.data));
</script>

<div class="scroll">
	<table>
		{#if table.columns.length}
			<thead>
				<tr>
					<th scope="col"><span class="visually-hidden">Item</span></th>
					{#each table.columns as column, i (i)}<th scope="col">{column}</th>{/each}
				</tr>
			</thead>
		{/if}
		<tbody>
			{#each table.rows as row (row.label)}
				{@const card = linkedCard(row.refs, visual)}
				<tr>
					<th scope="row">
						{#if card}<a href={cardHref(card)} title="Open card: {card.title}">
								{row.label}
							</a>{:else}{row.label}{/if}
					</th>
					{#each row.cells as cell, c (c)}<td>{cell}</td>{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroll {
		overflow-x: auto;
	}

	table {
		width: 100%;
		border-collapse: separate;
		border-spacing: 0;
		font-size: var(--text-sm);
	}

	th,
	td {
		padding: var(--space-2) var(--space-3);
		border-bottom: 1px solid var(--line);
		text-align: left;
		vertical-align: top;
	}

	thead th {
		color: var(--subject-title, var(--ink-soft));
		font-weight: 600;
		border-bottom-color: var(--subject-line, var(--line-strong));
	}

	tbody th {
		font-weight: 560;
		color: var(--ink);
	}

	tbody th a {
		text-decoration: underline;
		text-decoration-color: var(--subject-line, var(--line-strong));
		text-underline-offset: 3px;
	}

	tbody tr:last-child > * {
		border-bottom: none;
	}
</style>
