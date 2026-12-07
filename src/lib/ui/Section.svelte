<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		title: string;
		/** Shown after the title, e.g. a count. */
		note?: string;
		children: Snippet;
	};

	let { title, note, children }: Props = $props();
</script>

<section>
	<h3>
		{title}{#if note}<span class="note">{note}</span>{/if}
	</h3>
	{@render children()}
</section>

<style>
	section {
		display: grid;
		gap: var(--space-3);
		align-content: start;
		min-width: 0;
	}

	h3 {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		font-size: var(--text-xs);
		font-weight: 650;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--subject-title, var(--ink-faint));
	}

	.note {
		font-weight: 500;
		letter-spacing: 0;
		text-transform: none;
		color: var(--ink-faint);
	}
</style>
