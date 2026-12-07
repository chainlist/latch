<script lang="ts">
	import type { ZoneCard } from '#lib/api/types.ts';
	import Diagram from '#lib/diagram/Diagram.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import TypeIcon from '#lib/ui/TypeIcon.svelte';

	type Props = {
		card: ZoneCard;
		/** Opens the card in the focus panel. */
		href: string;
		focused: boolean;
		/** Where a diagram node that stands for a card leads. */
		cardHref: (cardId: string) => string;
	};

	let { card, href, focused, cardHref }: Props = $props();
</script>

<article class="mechanism" class:focused>
	<a class="head" {href} data-sveltekit-reset="false">
		<TypeIcon type="mechanism" />
		<div>
			<h3>{card.title}</h3>
			<p>{card.summary}</p>
		</div>
		<StatusBadge status={card.epistemicStatus} quiet />
	</a>
	{#if card.payload.diagram}
		<Diagram diagram={card.payload.diagram} {cardHref} label={card.title} />
	{/if}
</article>

<style>
	.mechanism {
		display: grid;
		gap: var(--space-4);
		padding: var(--space-4) var(--space-5) var(--space-5);
		border: 1px solid var(--subject-line);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	.mechanism.focused {
		border-color: var(--subject-stroke);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--subject-stroke) 22%, transparent);
	}

	.head {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
	}

	.head > div {
		flex: 1;
		min-width: 0;
	}

	.head :global(.type-icon) {
		margin-top: 2px;
	}

	.head:hover h3 {
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	p {
		margin-top: 2px;
		font-size: var(--text-sm);
		color: var(--ink-soft);
	}
</style>
