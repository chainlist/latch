<script lang="ts" module>
	export interface Crumb {
		label: string;
		href?: string;
		/** Subject color key, to tint the crumb. */
		color?: string;
	}
</script>

<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';

	let { items }: { items: Crumb[] } = $props();
</script>

<nav aria-label="Breadcrumb">
	<ol>
		{#each items as crumb, i (i)}
			<li data-color={crumb.color}>
				{#if i > 0}<ChevronRight size={14} aria-hidden="true" />{/if}
				{#if crumb.href && i < items.length - 1}
					<a href={crumb.href}>{crumb.label}</a>
				{:else}
					<span aria-current={i === items.length - 1 ? 'page' : undefined}>{crumb.label}</span>
				{/if}
			</li>
		{/each}
	</ol>
</nav>

<style>
	ol {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--text-sm);
		color: var(--ink-faint);
	}

	li {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		min-width: 0;
	}

	a {
		color: var(--subject-title, var(--ink-soft));
		font-weight: 540;
	}

	a:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	[aria-current] {
		color: var(--ink-soft);
	}
</style>
