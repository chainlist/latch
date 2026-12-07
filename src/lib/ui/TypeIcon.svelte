<script lang="ts">
	import type { CardType } from '#lib/api/types.ts';
	import { CARD_TYPES } from '#lib/domain/labels.ts';

	import { TYPE_ICONS } from './type-icons.ts';

	let { type, size = 16 }: { type: CardType; size?: number } = $props();
	const Icon = $derived(TYPE_ICONS[type]);
</script>

<span class="type-icon" data-type={type} title={CARD_TYPES[type].label}>
	<Icon {size} strokeWidth={2} aria-hidden="true" />
</span>

<style>
	.type-icon {
		display: inline-flex;
		flex: none;
		color: var(--subject-title, var(--ink-soft));
	}
	.type-icon[data-type='decision'] {
		color: var(--state-agreed);
	}
	.type-icon[data-type='risk'] {
		color: var(--state-unresolved);
	}
</style>
