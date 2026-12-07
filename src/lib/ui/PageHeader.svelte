<script lang="ts">
	import type { Snippet } from 'svelte';

	import Breadcrumbs, { type Crumb } from './Breadcrumbs.svelte';

	type Props = {
		crumbs: Crumb[];
		title: string;
		description?: string | null;
		/** Subject color key of the page. */
		color?: string;
		/** Shared with the tile this page zooms into, for the view transition. */
		transitionName?: string;
		meta?: Snippet;
		aside?: Snippet;
	};

	let { crumbs, title, description, color, transitionName, meta, aside }: Props = $props();
</script>

<header class="page-header" data-color={color} style:view-transition-name={transitionName}>
	<div class="text">
		<Breadcrumbs items={crumbs} />
		<h1>{title}</h1>
		{#if description}<p class="description">{description}</p>{/if}
		{#if meta}<div class="meta-row">{@render meta()}</div>{/if}
	</div>
	{#if aside}<div class="aside">{@render aside()}</div>{/if}
</header>

<style>
	.page-header {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--space-4);
		padding: var(--space-5) var(--space-5) var(--space-4);
		border: 1px solid var(--subject-line, var(--line));
		border-radius: var(--radius-lg);
		background: var(--subject-fill, var(--surface));
		color: var(--subject-ink, var(--ink));
	}

	.text {
		display: grid;
		gap: var(--space-2);
		min-width: 0;
	}

	h1 {
		color: var(--subject-title, var(--ink));
	}

	.description {
		max-width: 72ch;
		color: color-mix(in srgb, var(--subject-ink, var(--ink)) 80%, transparent);
	}

	.meta-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.aside {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
