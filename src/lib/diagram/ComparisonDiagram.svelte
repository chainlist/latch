<script lang="ts">
	import type { DiagramRow } from '#lib/api/types.ts';

	let { columns, rows }: { columns: string[]; rows: DiagramRow[] } = $props();
</script>

<div class="scroll">
	<table>
		<thead>
			<tr>
				<th scope="col"><span class="visually-hidden">Item</span></th>
				{#each columns as column, i (i)}<th scope="col">{column}</th>{/each}
			</tr>
		</thead>
		<tbody>
			{#each rows as row, r (r)}
				<tr>
					<th scope="row">{row.label}</th>
					{#each columns as _, c (c)}<td>{row.values[c] ?? ''}</td>{/each}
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

	tbody tr:last-child > * {
		border-bottom: none;
	}
</style>
