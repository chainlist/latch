<script lang="ts">
	import type { VisualCard, VisualView } from '#lib/api/types.ts';

	import { isGraph } from './data.ts';
	import Visual from './Visual.svelte';

	type Props = {
		visuals: VisualView[];
		cardHref?: (card: VisualCard) => string;
		/** Keeps every visual in one column, for narrow places like the card panel. */
		narrow?: boolean;
	};

	let { visuals, cardHref, narrow = false }: Props = $props();
</script>

<!-- Graphs take the full width; data views sit side by side when there is room. -->
<div class="visuals" class:narrow>
	{#each visuals as visual (visual.id)}
		<div class="panel" class:wide={isGraph(visual.type)}>
			<Visual {visual} {cardHref} />
		</div>
	{/each}
</div>

<style>
	.visuals {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
		gap: var(--space-4);
		align-items: start;
	}

	.visuals.narrow {
		grid-template-columns: minmax(0, 1fr);
	}

	.panel {
		min-width: 0;
		padding: var(--space-4) var(--space-5);
		border: 1px solid var(--line);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow);
	}

	.wide {
		grid-column: 1 / -1;
	}

	.narrow .panel {
		padding: 0;
		border: none;
		box-shadow: none;
	}
</style>
