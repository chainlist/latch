<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		label: string;
		/** Keeps the label for assistive technology only. */
		hideLabel?: boolean;
		hint?: string;
		/** Spans every column of a grid form. */
		wide?: boolean;
		/** The control: an input, a textarea or a select. */
		children: Snippet;
	};

	let { label, hideLabel = false, hint, wide = false, children }: Props = $props();
</script>

<label class="field" class:wide>
	<span class:visually-hidden={hideLabel}>{label}</span>
	{@render children()}
	{#if hint}<small>{hint}</small>{/if}
</label>

<style>
	.field {
		display: grid;
		gap: var(--space-1);
		font-size: var(--text-sm);
		font-weight: 560;
		color: var(--ink-soft);
	}

	.wide {
		grid-column: 1 / -1;
	}

	small {
		font-size: var(--text-xs);
		font-weight: 400;
		color: var(--ink-faint);
	}

	.field :global(:is(input, textarea, select)) {
		width: 100%;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--line-strong);
		border-radius: var(--radius);
		background: var(--surface);
		font-weight: 400;
		color: var(--ink);
	}

	.field :global(textarea) {
		resize: vertical;
		min-height: 180px;
		line-height: 1.5;
	}

	.field :global(:is(input, textarea, select):focus) {
		outline: 2px solid color-mix(in srgb, var(--focus) 40%, transparent);
		border-color: var(--focus);
	}
</style>
