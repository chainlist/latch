<script lang="ts">
	import type { CardPayload } from '#lib/api/types.ts';
	import { formatDay, withUnit } from '#lib/domain/format.ts';
	import { ACTION_STATUSES } from '#lib/domain/labels.ts';

	import ExternalLink from './ExternalLink.svelte';

	let { payload, effectiveDate }: { payload: CardPayload; effectiveDate: string | null } = $props();

	/** The type-specific fields the payload states, in reading order. */
	const fields = $derived(
		[
			['Value', payload.value && withUnit(payload.value, payload.unit)],
			['Why', payload.rationale],
			['Scope', payload.scope],
			['Owner', payload.owner],
			['Due', payload.dueDate && formatDay(payload.dueDate)],
			['Status', payload.actionStatus && ACTION_STATUSES[payload.actionStatus]],
			['Impact', payload.impact],
			['Mitigation', payload.mitigation],
			['Effective', effectiveDate && formatDay(effectiveDate)]
		].filter((field): field is [string, string] => Boolean(field[1]))
	);
</script>

{#if fields.length || payload.url}
	<dl class="fields">
		{#each fields as [label, value] (label)}
			<div>
				<dt>{label}</dt>
				<dd>{value}</dd>
			</div>
		{/each}
		{#if payload.url}
			<div>
				<dt>Link</dt>
				<dd><ExternalLink url={payload.url} /></dd>
			</div>
		{/if}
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
