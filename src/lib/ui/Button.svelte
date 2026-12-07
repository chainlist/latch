<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	type Props = Omit<HTMLButtonAttributes, 'children'> & {
		/** Renders a link instead of a button. */
		href?: string;
		variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
		size?: 'sm' | 'md';
		icon?: LucideIcon;
		/** Spins the icon and blocks clicks. */
		busy?: boolean;
		children?: Snippet;
	};

	let {
		href,
		variant = 'secondary',
		size = 'md',
		icon: Icon,
		busy = false,
		children,
		disabled,
		title,
		'aria-label': ariaLabel,
		...rest
	}: Props = $props();
</script>

{#snippet content()}
	{#if Icon}
		<span class="icon" class:spin={busy}>
			<Icon size={size === 'sm' ? 14 : 16} strokeWidth={2} />
		</span>
	{/if}
	{#if children}<span>{@render children()}</span>{/if}
{/snippet}

{#if href && !disabled}
	<a
		{href}
		{title}
		aria-label={ariaLabel}
		class="button {variant} {size}"
		class:icon-only={!children}
	>
		{@render content()}
	</a>
{:else}
	<button
		type="button"
		class="button {variant} {size}"
		class:icon-only={!children}
		disabled={disabled || busy}
		aria-busy={busy || undefined}
		{title}
		aria-label={ariaLabel}
		{...rest}
	>
		{@render content()}
	</button>
{/if}

<style>
	.button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-2);
		height: 36px;
		padding: 0 var(--space-4);
		border: 1px solid transparent;
		border-radius: var(--radius);
		font-weight: 560;
		font-size: var(--text-md);
		white-space: nowrap;
		transition:
			background-color 120ms,
			border-color 120ms,
			opacity 120ms;
	}

	.sm {
		height: 28px;
		padding: 0 var(--space-3);
		font-size: var(--text-sm);
		border-radius: var(--radius-sm);
	}

	.icon-only {
		width: 36px;
		padding: 0;
	}
	.icon-only.sm {
		width: 28px;
	}

	.primary {
		background: var(--accent);
		color: var(--accent-ink);
	}
	.primary:hover:not(:disabled) {
		background: color-mix(in srgb, var(--accent) 85%, white);
	}

	.secondary {
		background: var(--surface);
		border-color: var(--line);
		box-shadow: var(--shadow);
	}
	.secondary:hover:not(:disabled) {
		border-color: var(--line-strong);
	}

	.ghost {
		background: transparent;
		color: var(--ink-soft);
	}
	.ghost:hover:not(:disabled) {
		background: color-mix(in srgb, var(--ink) 6%, transparent);
		color: var(--ink);
	}

	.danger {
		background: var(--surface);
		border-color: color-mix(in srgb, var(--danger) 35%, var(--line));
		color: var(--danger);
	}
	.danger:hover:not(:disabled) {
		background: var(--danger-soft);
	}

	button:disabled {
		opacity: 0.55;
		cursor: default;
	}

	.icon {
		display: inline-flex;
	}

	.spin {
		animation: spin 900ms linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
