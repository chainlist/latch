<script lang="ts">
	import Inbox from '@lucide/svelte/icons/inbox';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';

	import type { CardType, ZoneCard } from '#lib/api/types.ts';
	import { count } from '#lib/domain/format.ts';
	import { CARD_TYPE_ORDER, CARD_TYPES } from '#lib/domain/labels.ts';
	import CardPanel from '#lib/knowledge/CardPanel.svelte';
	import CardTile from '#lib/knowledge/CardTile.svelte';
	import MechanismCard from '#lib/knowledge/MechanismCard.svelte';
	import { zoneTransition } from '#lib/knowledge/transition-names.ts';
	import {
		cardHref,
		focusedCard,
		mapHref,
		subjectHref,
		withFocusedCard,
		zoneHref
	} from '#lib/navigation/routes.ts';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import PageHeader from '#lib/ui/PageHeader.svelte';
	import Section from '#lib/ui/Section.svelte';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const view = $derived(data.view);
	const subject = $derived(view.subject);
	const focused = $derived(focusedCard(page.url));

	const mechanisms = $derived(view.cards.filter((card) => card.type === 'mechanism'));
	const groups = $derived(
		CARD_TYPE_ORDER.filter((type) => type !== 'mechanism')
			.map((type): [CardType, ZoneCard[]] => [
				type,
				view.cards.filter((card) => card.type === type)
			])
			.filter(([, cards]) => cards.length > 0)
	);

	const focusHref = (cardId: string) => withFocusedCard(page.url, cardId);
	/** Cards of this zone open in place; others go to their own zone. */
	const nodeHref = (cardId: string) =>
		view.cards.some((card) => card.id === cardId) ? focusHref(cardId) : cardHref(cardId);

	function closePanel() {
		void goto(withFocusedCard(page.url, null), { reset: false });
	}

	function onkeydown(event: KeyboardEvent) {
		// Escape inside a dialog (the source view) closes that dialog only.
		const inDialog = event.target instanceof Element && event.target.closest('dialog');
		if (event.key === 'Escape' && focused && !inDialog) closePanel();
	}
</script>

<svelte:head><title>{view.zone.title} · {subject.title} · Vestige</title></svelte:head>
<svelte:window {onkeydown} />

<div class="zone" class:with-panel={!!focused} data-color={subject.colorKey}>
	<PageHeader
		crumbs={[
			{ label: 'Map', href: mapHref() },
			{ label: subject.title, href: subjectHref(subject.id), color: subject.colorKey },
			{ label: view.zone.title }
		]}
		title={view.zone.title}
		description={view.zone.description}
		color={subject.colorKey}
		transitionName={zoneTransition(view.zone.id)}
	>
		{#snippet meta()}
			<span class="meta">{count(view.cards.length, 'card')}</span>
		{/snippet}
	</PageHeader>

	{#if view.siblings.length > 1}
		<nav class="siblings" aria-label="Other zones of {subject.title}">
			{#each view.siblings as sibling (sibling.id)}
				<a
					href={zoneHref(subject.id, sibling.id)}
					aria-current={sibling.id === view.zone.id ? 'page' : undefined}
				>
					{sibling.title}
				</a>
			{/each}
		</nav>
	{/if}

	{#if view.cards.length === 0}
		<EmptyState icon={Inbox} title="Nothing in this zone yet">
			New captures that concern {view.zone.title} will add their cards here.
		</EmptyState>
	{/if}

	{#each mechanisms as card (card.id)}
		<MechanismCard
			{card}
			href={focusHref(card.id)}
			focused={focused === card.id}
			cardHref={nodeHref}
		/>
	{/each}

	{#if groups.length}
		<div class="groups">
			{#each groups as [type, cards] (type)}
				<Section title={CARD_TYPES[type].group} note={String(cards.length)}>
					{#each cards as card (card.id)}
						<CardTile {card} href={focusHref(card.id)} focused={focused === card.id} />
					{/each}
				</Section>
			{/each}
		</div>
	{/if}
</div>

{#if focused}
	<!-- Re-read the card when the zone is reloaded (after a capture or an undo). -->
	{#key data.view}
		<CardPanel cardId={focused} onclose={closePanel} />
	{/key}
{/if}

<style>
	.zone {
		display: grid;
		gap: var(--space-5);
		transition: padding 180ms cubic-bezier(0.2, 0, 0, 1);
	}

	@media (min-width: 1180px) {
		/* Keep the cards clear of the focus panel, which covers the right edge. */
		.zone.with-panel {
			padding-right: max(
				0px,
				calc(var(--panel-width) - max(0px, (100vw - var(--content-width)) / 2))
			);
		}
	}

	.siblings {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.siblings a {
		padding: var(--space-1) var(--space-3);
		border: 1px solid var(--subject-line);
		border-radius: 999px;
		background: var(--subject-soft);
		color: var(--subject-ink);
		font-size: var(--text-sm);
		font-weight: 520;
	}

	.siblings a:hover {
		border-color: var(--subject-stroke);
	}

	.siblings a[aria-current='page'] {
		border-color: var(--subject-stroke);
		background: var(--subject-stroke);
		color: white;
	}

	.groups {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
		gap: var(--space-5);
		align-items: start;
	}
</style>
