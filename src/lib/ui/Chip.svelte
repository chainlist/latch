<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		href?: string;
		/** A subject color key; neutral when absent. */
		color?: string;
		/** Inferred or conceptual: drawn dashed. */
		dashed?: boolean;
		title?: string;
		children: Snippet;
	};

	let { href, color, dashed = false, title, children }: Props = $props();
</script>

{#if href}
	<a {href} class="chip" class:dashed data-color={color} {title}>{@render children()}</a>
{:else}
	<span class="chip" class:dashed data-color={color} {title}>{@render children()}</span>
{/if}

<style>
	.chip {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		max-width: 100%;
		padding: 2px var(--space-2);
		border: 1px solid var(--subject-line, var(--line));
		border-radius: 999px;
		background: var(--subject-soft, var(--surface));
		color: var(--subject-ink, var(--ink-soft));
		font-size: var(--text-xs);
		font-weight: 540;
		line-height: 18px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	a.chip:hover {
		border-color: var(--subject-stroke, var(--line-strong));
	}

	.dashed {
		border-style: dashed;
	}
</style>
