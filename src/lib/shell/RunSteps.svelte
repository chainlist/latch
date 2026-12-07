<!--
	The steps of a capture's run, as a trace: each step appears when it
	starts, then shows what it did and cost, why it was skipped, or why it
	failed. Shown live while the run goes on, and with the result after.
-->
<script lang="ts">
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import CircleMinus from '@lucide/svelte/icons/circle-minus';
	import CircleX from '@lucide/svelte/icons/circle-x';

	import type { StepReport } from '#lib/api/types.ts';
	import { stepSummary, stepTitle } from '#lib/domain/format.ts';
	import Loading from '#lib/ui/Loading.svelte';

	let { steps }: { steps: StepReport[] } = $props();

	const ICONS = { done: CircleCheck, skipped: CircleMinus, failed: CircleX };
</script>

<ol class="steps" aria-label="Steps" aria-live="polite">
	{#each steps as report (report.step)}
		{@const summary = stepSummary(report)}
		<li class="step" data-status={report.status}>
			{#if report.status === 'running'}
				<span class="live"><Loading label={stepTitle(report)} /></span>
			{:else}
				{@const Icon = ICONS[report.status]}
				<Icon size={16} aria-hidden="true" />
				<span class="title">{stepTitle(report)}</span>
				{#if summary}<span class="detail">{summary}</span>{/if}
				{#if report.status === 'failed' && report.error}
					<p class="detail error">{report.error}</p>
				{/if}
			{/if}
		</li>
	{/each}
</ol>

<style>
	.steps {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--text-sm);
	}

	.step {
		display: grid;
		grid-template-columns: auto 1fr;
		align-items: center;
		column-gap: var(--space-2);
		row-gap: var(--space-1);
	}

	.live {
		grid-column: 1 / -1;
	}

	.detail {
		grid-column: 2;
		margin: 0;
		font-size: var(--text-xs);
		color: var(--ink-soft);
	}

	.step[data-status='done'] > :global(svg) {
		color: var(--state-agreed);
	}

	.step[data-status='skipped'] {
		color: var(--ink-faint);
	}

	.step[data-status='failed'] > :global(svg),
	.error {
		color: var(--danger);
	}
</style>
