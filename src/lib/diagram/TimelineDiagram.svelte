<script lang="ts">
	import type { DiagramEvent } from '#lib/api/types.ts';

	let { events }: { events: DiagramEvent[] } = $props();
</script>

<ol class="timeline">
	{#each events as event, i (i)}
		<li>
			<span class="dot" aria-hidden="true"></span>
			<div>
				<div class="head">
					<strong>{event.label}</strong>
					{#if event.date}<span class="meta">{event.date}</span>{/if}
				</div>
				{#if event.detail}<p>{event.detail}</p>{/if}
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

	p {
		margin-top: 2px;
		color: var(--ink-soft);
		font-size: var(--text-sm);
	}
</style>
