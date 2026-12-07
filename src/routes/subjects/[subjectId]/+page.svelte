<script lang="ts">
	import { count, formatDay, joinParts } from '#lib/domain/format.ts';
	import { relationLabel } from '#lib/domain/labels.ts';
	import { subjectTransition } from '#lib/knowledge/transition-names.ts';
	import ZoneTile from '#lib/knowledge/ZoneTile.svelte';
	import { mapHref, subjectHref } from '#lib/navigation/routes.ts';
	import Chip from '#lib/ui/Chip.svelte';
	import PageHeader from '#lib/ui/PageHeader.svelte';
	import VisualList from '#lib/visual/VisualList.svelte';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const view = $derived(data.view);
	const subject = $derived(view.subject);
</script>

<svelte:head><title>{subject.title} · Vestige</title></svelte:head>

<!-- The header stays neutral: on this page each zone shows its own color. -->
<div class="subject">
	<PageHeader
		crumbs={[{ label: 'Map', href: mapHref() }, { label: subject.title }]}
		title={subject.title}
		description={subject.description}
		transitionName={subjectTransition(subject.id)}
	>
		{#snippet meta()}
			<span class="meta">
				{joinParts([
					count(view.zones.length, 'zone'),
					subject.lastSourceDate && `last source ${formatDay(subject.lastSourceDate)}`
				])}
			</span>
		{/snippet}
		{#snippet aside()}
			{#each view.related as link (link.id)}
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
		{/snippet}
	</PageHeader>

	{#if view.visuals.length}
		<section aria-label="Overview of {subject.title}" data-color={subject.colorKey}>
			<VisualList visuals={view.visuals} />
		</section>
	{/if}

	<section class="zones" aria-label="Zones of {subject.title}">
		{#each view.zones as zone (zone.id)}
			<ZoneTile subjectId={subject.id} {zone} />
		{/each}
	</section>
</div>

<style>
	.subject {
		display: grid;
		gap: var(--space-5);
	}

	/* Two columns, like the map (spec 5.6). */
	.zones {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-3);
	}

	@media (max-width: 860px) {
		.zones {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
