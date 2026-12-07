<script lang="ts">
	import ZoomIn from '@lucide/svelte/icons/zoom-in';

	import type { ZonePreview } from '#lib/api/types.ts';
	import { count } from '#lib/domain/format.ts';
	import { zoneHref } from '#lib/navigation/routes.ts';

	import { zoneTransition } from './transition-names.ts';

	let { subjectId, zone }: { subjectId: string; zone: ZonePreview } = $props();
	const hidden = $derived(zone.cardCount - zone.previews.length);
</script>

<!-- A zone on its subject's page: its own color, a few preview labels
     (spec 5.6) and the way in to its cards. -->
<a
	class="zone"
	data-color={zone.colorKey}
	href={zoneHref(subjectId, zone.id)}
	title={zone.description ?? undefined}
	style:view-transition-name={zoneTransition(zone.id)}
>
	<header>
		<h3>{zone.title}</h3>
		<ZoomIn size={16} aria-hidden="true" />
	</header>
	{#if zone.previews.length}
		<ul>
			{#each zone.previews as preview, i (i)}<li>{preview}</li>{/each}
			{#if hidden > 0}
				<li class="more">+{count(hidden, 'more card', 'more cards')}</li>
			{/if}
		</ul>
	{/if}
</a>

<style>
	.zone {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-2) var(--space-2);
		border: 1px solid var(--subject-line);
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--subject-fill) 30%, var(--surface));
		color: var(--subject-ink);
		transition: border-color 120ms;
	}

	.zone:hover {
		border-color: var(--subject-stroke);
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		padding: 0 var(--space-1) 0 var(--space-2);
		color: var(--ink-soft);
	}

	h3 {
		min-width: 0;
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
		font-size: var(--text-lg);
		font-weight: 450;
		color: var(--subject-title);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		padding: var(--space-2) var(--space-2);
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--subject-fill) 80%, var(--surface));
		font-size: var(--text-sm);
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	.more {
		border: 1px dashed var(--subject-line);
		background: transparent;
		color: var(--subject-title);
	}
</style>
