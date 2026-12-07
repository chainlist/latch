<script lang="ts">
	import X from '@lucide/svelte/icons/x';

	import { getCard } from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import type { EvidenceView } from '#lib/api/types.ts';
	import { CARD_TYPES, LIFECYCLE_STATUSES } from '#lib/domain/labels.ts';
	import { cardHref, placeHref } from '#lib/navigation/routes.ts';
	import Diagram from '#lib/diagram/Diagram.svelte';
	import Button from '#lib/ui/Button.svelte';
	import Chip from '#lib/ui/Chip.svelte';
	import Loading from '#lib/ui/Loading.svelte';
	import Notice from '#lib/ui/Notice.svelte';
	import Section from '#lib/ui/Section.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import TypeIcon from '#lib/ui/TypeIcon.svelte';

	import CardFields from './CardFields.svelte';
	import EvidenceList from './EvidenceList.svelte';
	import RelatedList from './RelatedList.svelte';
	import SourceDialog, { type SourceRequest } from './SourceDialog.svelte';
	import VersionHistory from './VersionHistory.svelte';

	type Props = {
		/** Level 4: the focused card. The panel reads it when it opens. */
		cardId: string;
		onclose: () => void;
	};

	let { cardId, onclose }: Props = $props();

	const card = resource(() => cardId, getCard);
	let source = $state<SourceRequest | null>(null);

	const supporting = (evidence: EvidenceView[], key: string | null) =>
		evidence.filter((item) => item.supports === key);
</script>

<aside class="panel" aria-label="Card details" data-color={card.data?.home.colorKey}>
	<header>
		{#if card.data}
			<span class="type">
				<TypeIcon type={card.data.type} />
				{CARD_TYPES[card.data.type].label}
			</span>
		{/if}
		<Button variant="ghost" size="sm" icon={X} aria-label="Close card" onclick={onclose} />
	</header>

	{#if card.loading}
		<div class="body"><Loading /></div>
	{:else if card.error}
		<div class="body"><Notice tone="error">{card.error.message}</Notice></div>
	{:else if card.data}
		{@const data = card.data}
		{@const alternatives = data.payload.alternatives ?? []}
		{@const unattached = supporting(data.evidence, null)}
		<div class="body">
			<div class="lead">
				<h2>{data.title}</h2>
				<div class="badges">
					<StatusBadge status={data.epistemicStatus} />
					{#if data.lifecycleStatus !== 'active'}
						<span class="meta">{LIFECYCLE_STATUSES[data.lifecycleStatus]}</span>
					{/if}
				</div>
				<p class="summary">{data.summary}</p>
			</div>

			<CardFields payload={data.payload} effectiveDate={data.effectiveDate} />

			{#if alternatives.length}
				<Section title="Positions">
					<ul class="alternatives">
						{#each alternatives as alternative (alternative.key)}
							{@const support = supporting(data.evidence, alternative.key)}
							<li>
								<strong>{alternative.label}</strong>
								{#if alternative.detail}<p>{alternative.detail}</p>{/if}
								{#if support.length}
									<EvidenceList items={support} onshow={(r) => (source = r)} />
								{/if}
							</li>
						{/each}
					</ul>
				</Section>
			{/if}

			{#if data.payload.diagram}
				<Section title="How it works">
					<Diagram diagram={data.payload.diagram} {cardHref} label={data.title} />
				</Section>
			{/if}

			<Section title="Where it lives">
				<div class="places">
					<Chip href={placeHref(data.home)} color={data.home.colorKey}>
						{data.home.subjectTitle} / {data.home.zoneTitle}
					</Chip>
					{#each data.alsoIn as place (place.zoneId)}
						<Chip href={placeHref(place, data.id)} color={place.colorKey} dashed>
							Also in {place.subjectTitle} / {place.zoneTitle}
						</Chip>
					{/each}
				</div>
			</Section>

			{#if data.related.length}
				<Section title="Linked knowledge"><RelatedList items={data.related} /></Section>
			{/if}

			{#if unattached.length}
				<Section title="Evidence" note={String(unattached.length)}>
					<EvidenceList items={unattached} onshow={(r) => (source = r)} />
				</Section>
			{/if}

			<VersionHistory cardId={data.id} revision={data.revision} />
		</div>
	{/if}
</aside>

<SourceDialog request={source} onclose={() => (source = null)} />

<style>
	.panel {
		position: fixed;
		top: var(--topbar-height);
		right: 0;
		bottom: 0;
		z-index: 20;
		display: flex;
		flex-direction: column;
		width: var(--panel-width);
		border-left: 1px solid var(--line);
		background: var(--surface);
		box-shadow: var(--shadow-raised);
		animation: slide-in 180ms cubic-bezier(0.2, 0, 0, 1);
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		min-height: 52px;
		padding: var(--space-2) var(--space-3) var(--space-2) var(--space-5);
		border-bottom: 1px solid var(--line);
		background: var(--subject-fill, var(--surface));
	}

	.type {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--subject-title, var(--ink-soft));
	}

	.body {
		display: grid;
		gap: var(--space-5);
		padding: var(--space-5);
		overflow-y: auto;
	}

	.lead {
		display: grid;
		gap: var(--space-2);
	}

	.badges {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.summary {
		font-size: var(--text-lg);
		line-height: 1.5;
	}

	.alternatives {
		display: grid;
		gap: var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.alternatives li {
		display: grid;
		gap: var(--space-2);
		padding: var(--space-3);
		border: 1px solid var(--line);
		border-radius: var(--radius);
	}

	.alternatives p {
		font-size: var(--text-sm);
		color: var(--ink-soft);
	}

	.places {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	@keyframes slide-in {
		from {
			transform: translateX(24px);
			opacity: 0;
		}
	}
</style>
