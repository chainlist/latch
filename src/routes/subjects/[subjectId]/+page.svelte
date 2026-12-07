<script lang="ts">
	import ArrowRight from '@lucide/svelte/icons/circle-arrow-right';

	import { count, formatDay, joinParts } from '#lib/domain/format.ts';
	import { relationLabel } from '#lib/domain/labels.ts';
	import Diagram from '#lib/diagram/Diagram.svelte';
	import { subjectTransition } from '#lib/knowledge/transition-names.ts';
	import ZoneTile from '#lib/knowledge/ZoneTile.svelte';
	import { cardHref, mapHref, subjectHref, zoneHref } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chip from '#lib/ui/Chip.svelte';
	import PageHeader from '#lib/ui/PageHeader.svelte';
	import Section from '#lib/ui/Section.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const view = $derived(data.view);
	const subject = $derived(view.subject);
</script>

<svelte:head><title>{subject.title} · Vestige</title></svelte:head>

<div class="subject" data-color={subject.colorKey}>
	<PageHeader
		crumbs={[{ label: 'Map', href: mapHref() }, { label: subject.title }]}
		title={subject.title}
		description={subject.description}
		color={subject.colorKey}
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

	{#if view.overview}
		{@const overview = view.overview}
		<section class="overview" aria-labelledby="overview-title">
			<div class="overview-head">
				<div>
					<h2 id="overview-title">{overview.title}</h2>
					<p>{overview.summary}</p>
				</div>
				<div class="overview-actions">
					<StatusBadge status={overview.epistemicStatus} quiet />
					<Button
						variant="ghost"
						size="sm"
						icon={ArrowRight}
						href={zoneHref(subject.id, overview.zoneId, overview.cardId)}
					>
						Open card
					</Button>
				</div>
			</div>
			<Diagram diagram={overview.diagram} {cardHref} label={overview.title} />
		</section>
	{/if}

	<Section title="Zones" note={count(view.zones.length, 'zone')}>
		<div class="zones">
			{#each view.zones as zone (zone.id)}
				<ZoneTile subjectId={subject.id} {zone} />
			{/each}
		</div>
	</Section>
</div>

<style>
	.subject {
		display: grid;
		gap: var(--space-5);
	}

	.overview {
		display: grid;
		gap: var(--space-4);
		padding: var(--space-5);
		border: 1px solid var(--line);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	.overview-head {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.overview-head h2 {
		font-size: var(--text-lg);
	}

	.overview-head p {
		max-width: 72ch;
		margin-top: var(--space-1);
		color: var(--ink-soft);
		font-size: var(--text-sm);
	}

	.overview-actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.zones {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
		gap: var(--space-4);
	}
</style>
