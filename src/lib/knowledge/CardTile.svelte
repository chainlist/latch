<script lang="ts">
	import Quote from '@lucide/svelte/icons/quote';

	import type { ZoneCard } from '#lib/api/types.ts';
	import { withUnit } from '#lib/domain/format.ts';
	import { ACTION_STATUSES } from '#lib/domain/labels.ts';
	import Chip from '#lib/ui/Chip.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import TypeIcon from '#lib/ui/TypeIcon.svelte';

	type Props = {
		card: ZoneCard;
		/** Opens the card in the focus panel. */
		href: string;
		focused: boolean;
	};

	let { card, href, focused }: Props = $props();
	const payload = $derived(card.payload);
</script>

<a
	class="card"
	class:focused
	class:secondary={!card.isPrimary}
	{href}
	data-sveltekit-reset="false"
	aria-current={focused ? 'true' : undefined}
>
	<div class="head">
		<TypeIcon type={card.type} />
		<h4>{card.title}</h4>
	</div>

	{#if payload.value}
		<p class="value">{withUnit(payload.value, payload.unit)}</p>
	{/if}
	<p class="summary">{card.summary}</p>

	<div class="foot">
		<StatusBadge status={card.epistemicStatus} quiet />
		{#if card.type === 'action' && payload.actionStatus}
			<span class="meta">{ACTION_STATUSES[payload.actionStatus]}</span>
		{/if}
		{#if payload.owner}<span class="meta">{payload.owner}</span>{/if}
		{#if card.home}
			<Chip
				color={card.home.colorKey}
				title="Primary place: {card.home.subjectTitle} / {card.home.zoneTitle}"
			>
				From {card.home.zoneTitle}
			</Chip>
		{/if}
		<span class="meta evidence" title="Supporting excerpts">
			<Quote size={12} aria-hidden="true" />{card.evidenceCount}
		</span>
	</div>
</a>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface);
		box-shadow: var(--shadow);
		transition:
			border-color 120ms,
			box-shadow 120ms;
	}

	.card:hover {
		border-color: var(--subject-line);
	}

	.card.focused {
		border-color: var(--subject-stroke);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--subject-stroke) 22%, transparent);
	}

	.card.secondary {
		border-style: dashed;
	}

	.head {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
	}

	.head :global(.type-icon) {
		margin-top: 1px;
	}

	h4 {
		font-size: var(--text-md);
		font-weight: 600;
		line-height: 1.35;
	}

	.value {
		font-size: var(--text-xl);
		font-weight: 650;
		letter-spacing: -0.01em;
		color: var(--subject-title);
	}

	.summary {
		font-size: var(--text-sm);
		color: var(--ink-soft);
		display: -webkit-box;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}

	.foot {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.evidence {
		display: inline-flex;
		align-items: center;
		gap: 3px;
		margin-left: auto;
	}
</style>
