<script lang="ts">
	import type { DiagramMetric } from '#lib/api/types.ts';

	let { metrics }: { metrics: DiagramMetric[] } = $props();

	/** Bars share one scale unless a metric states its own maximum. */
	const scale = $derived(Math.max(...metrics.map((m) => m.max ?? m.value), 1));
	const share = (metric: DiagramMetric) =>
		Math.max(0, Math.min(1, metric.value / (metric.max ?? scale))) * 100;
</script>

<dl class="metrics">
	{#each metrics as metric, i (i)}
		<div class="metric">
			<dt>{metric.label}</dt>
			<dd>
				<span class="bar" aria-hidden="true"><span style:width="{share(metric)}%"></span></span>
				<span class="value">
					{metric.value.toLocaleString('en-GB')}{metric.max !== undefined
						? ` / ${metric.max.toLocaleString('en-GB')}`
						: ''}{metric.unit ? ` ${metric.unit}` : ''}
				</span>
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
</style>
