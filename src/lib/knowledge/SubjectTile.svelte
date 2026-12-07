<script lang="ts">
	import type { RelatedSubject, SubjectTile } from '#lib/api/types.ts';
	import { count, formatDay } from '#lib/domain/format.ts';
	import { relationLabel } from '#lib/domain/labels.ts';
	import { subjectHref, zoneHref } from '#lib/navigation/routes.ts';
	import Chip from '#lib/ui/Chip.svelte';

	import { subjectTransition, zoneTransition } from './transition-names.ts';

	type Props = {
		tile: SubjectTile;
		/** Subjects linked to this one, shown as chips rather than lines. */
		related: RelatedSubject[];
	};

	let { tile, related }: Props = $props();
	const hidden = $derived(tile.zoneCount - tile.zones.length);
</script>

<article
	class="subject"
	data-color={tile.colorKey}
	style:view-transition-name={subjectTransition(tile.id)}
>
	<a class="title" href={subjectHref(tile.id)}>
		<h2>{tile.title}</h2>
		{#if tile.description}<p>{tile.description}</p>{/if}
	</a>

	{#if tile.zones.length}
		<ul class="zones" aria-label="Zones of {tile.title}">
			{#each tile.zones as zone (zone.id)}
				<li>
					<a href={zoneHref(tile.id, zone.id)} style:view-transition-name={zoneTransition(zone.id)}>
						{zone.title}
					</a>
				</li>
			{/each}
			{#if hidden > 0}
				<li class="more">
					<a href={subjectHref(tile.id)}>+{count(hidden, 'more zone', 'more zones')}</a>
				</li>
			{/if}
		</ul>
	{/if}

	{#if related.length || tile.lastSourceDate}
		<footer>
			{#each related as link (link.id)}
				<Chip
					href={subjectHref(link.id)}
					color={link.colorKey}
					dashed={link.inferred}
					title={link.rationale ?? undefined}
				>
					{relationLabel(link.kind, link.outgoing)}
					{link.title}
				</Chip>
			{/each}
			{#if tile.lastSourceDate}
				<span class="meta date">Last source {formatDay(tile.lastSourceDate)}</span>
			{/if}
		</footer>
	{/if}
</article>

<style>
	.subject {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		padding: var(--space-5);
		border: 1.5px solid var(--subject-stroke);
		border-radius: var(--radius-lg);
		background: var(--subject-fill);
		color: var(--subject-ink);
	}

	.title {
		display: grid;
		gap: var(--space-1);
	}

	.title h2 {
		color: var(--subject-title);
	}

	.title:hover h2 {
		text-decoration: underline;
		text-decoration-thickness: 1.5px;
		text-underline-offset: 4px;
	}

	.title p {
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
		font-size: var(--text-sm);
		color: color-mix(in srgb, var(--subject-ink) 78%, transparent);
	}

	.zones {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.zones a {
		display: block;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--subject-line);
		border-radius: var(--radius);
		background: var(--subject-soft);
		font-weight: 520;
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
		transition:
			border-color 120ms,
			background-color 120ms;
	}

	.zones a:hover {
		border-color: var(--subject-stroke);
		background: var(--surface);
	}

	.more a {
		border-style: dashed;
		background: transparent;
		color: var(--subject-title);
	}

	footer {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		margin-top: auto;
	}

	.date {
		margin-left: auto;
		color: color-mix(in srgb, var(--subject-ink) 60%, transparent);
	}
</style>
