<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	type Props = {
		icon: LucideIcon;
		title: string;
		children?: Snippet;
		actions?: Snippet;
	};

	let { icon: Icon, title, children, actions }: Props = $props();
</script>

<section class="empty">
	<span class="icon"><Icon size={28} strokeWidth={1.6} aria-hidden="true" /></span>
	<h2>{title}</h2>
	{#if children}<p>{@render children()}</p>{/if}
	{#if actions}<div class="actions">{@render actions()}</div>{/if}
</section>

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-3);
		max-width: 520px;
		margin: var(--space-7) auto;
		padding: var(--space-6);
		text-align: center;
	}

	.icon {
		display: grid;
		place-items: center;
		width: 56px;
		height: 56px;
		border-radius: var(--radius-lg);
		background: var(--surface);
		border: 1px solid var(--line);
		color: var(--ink-soft);
	}

	p {
		color: var(--ink-soft);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: var(--space-2);
		margin-top: var(--space-2);
	}
</style>
