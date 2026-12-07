<script lang="ts">
	import type { CardPayload } from '#lib/api/types.ts';
	import { formatDay } from '#lib/domain/format.ts';
	import { ACTION_STATUSES } from '#lib/domain/labels.ts';

	let { payload, effectiveDate }: { payload: CardPayload; effectiveDate: string | null } = $props();

	/** What the card states beside its claims, in reading order. */
	const fields = $derived.by(() => {
		const action = payload.action;
		return [
			['Why', payload.rationale],
			['Who', action?.assignees.join(', ')],
			['Due', action && (action.dueDate ? formatDay(action.dueDate) : action.dueDateText)],
			['Status', action && ACTION_STATUSES[action.status]],
			['Effective', effectiveDate && formatDay(effectiveDate)]
		].filter((field): field is [string, string] => Boolean(field[1]));
	});
</script>

{#if fields.length}
	<dl class="fields">
		{#each fields as [label, value] (label)}
			<div>
				<dt>{label}</dt>
				<dd>{value}</dd>
			</div>
		{/each}
	</dl>
{/if}

<style>
	.fields {
		display: grid;
		gap: var(--space-2);
		margin: 0;
	}

	.fields > div {
		display: grid;
		grid-template-columns: 92px 1fr;
		gap: var(--space-3);
	}

	dt {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--ink-faint);
		padding-top: 2px;
	}

	dd {
		margin: 0;
		font-size: var(--text-sm);
	}
</style>
