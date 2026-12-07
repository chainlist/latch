<script lang="ts">
	import type { ZonePreview } from '#lib/api/types.ts';
	import { count, joinParts } from '#lib/domain/format.ts';
	import { zoneHref } from '#lib/navigation/routes.ts';

	import { zoneTransition } from './transition-names.ts';

	let { subjectId, zone }: { subjectId: string; zone: ZonePreview } = $props();
	const hidden = $derived(zone.cardCount - zone.previews.length);
</script>

<a
	class="zone"
	href={zoneHref(subjectId, zone.id)}
	style:view-transition-name={zoneTransition(zone.id)}
>
	<h3>{zone.title}</h3>
	{#if zone.description}<p class="description">{zone.description}</p>{/if}
	{#if zone.previews.length}
		<ul>
			{#each zone.previews as preview, i (i)}<li>{preview}</li>{/each}
		</ul>
	{/if}
	<p class="meta">
		{joinParts([
			count(zone.cardCount, 'card'),
			zone.openCount > 0 && `${zone.openCount} open`,
			hidden > 0 && `${hidden} more inside`
		])}
	</p>
</a>

<style>
	.zone {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding: var(--space-4);
		border: 1px solid var(--subject-line);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
		transition:
			border-color 120ms,
			transform 120ms;
	}

	.zone:hover {
		border-color: var(--subject-stroke);
	}

	h3 {
		color: var(--subject-title);
	}

	.description {
		font-size: var(--text-sm);
		color: var(--ink-soft);
	}

	ul {
		display: grid;
		gap: 6px;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		position: relative;
		padding-left: var(--space-4);
		font-size: var(--text-sm);
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	li::before {
		content: '';
		position: absolute;
		top: 0.55em;
		left: 2px;
		width: 7px;
		height: 7px;
		border: 1.5px solid var(--subject-stroke);
		border-radius: 2px;
	}

	.meta {
		margin-top: auto;
		padding-top: var(--space-1);
	}
</style>
