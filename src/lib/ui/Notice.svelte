<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		tone?: 'info' | 'error' | 'success';
		children: Snippet;
		actions?: Snippet;
	};

	let { tone = 'info', children, actions }: Props = $props();
</script>

<div class="notice {tone}" role={tone === 'error' ? 'alert' : 'status'}>
	<div class="text">{@render children()}</div>
	{#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
	.notice {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface-muted);
		font-size: var(--text-sm);
	}

	.error {
		border-color: color-mix(in srgb, var(--danger) 30%, var(--line));
		background: var(--danger-soft);
		color: color-mix(in srgb, var(--danger) 80%, black);
	}

	.success {
		border-color: color-mix(in srgb, var(--state-agreed) 30%, var(--line));
		background: color-mix(in srgb, var(--state-agreed) 8%, white);
	}

	.text {
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		gap: var(--space-2);
	}
</style>
