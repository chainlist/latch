<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import Button from './Button.svelte';

	type Props = {
		open: boolean;
		title: string;
		/** Called when the user dismisses the dialog (Escape, close button, backdrop). */
		onclose: () => void;
		width?: string;
		children: Snippet;
		footer?: Snippet;
	};

	let { open, title, onclose, width = '560px', children, footer }: Props = $props();
	let dialog = $state<HTMLDialogElement>();

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) dialog.showModal();
		if (!open && dialog.open) dialog.close();
	});

	function dismissOnBackdrop(event: MouseEvent) {
		if (event.target === dialog) onclose();
	}
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
	bind:this={dialog}
	style:--dialog-width={width}
	aria-labelledby="dialog-title"
	oncancel={(event) => {
		event.preventDefault();
		onclose();
	}}
	onclick={dismissOnBackdrop}
>
	{#if open}
		<div class="frame">
			<header>
				<h2 id="dialog-title">{title}</h2>
				<Button variant="ghost" size="sm" icon={X} aria-label="Close" onclick={onclose} />
			</header>
			<div class="body">{@render children()}</div>
			{#if footer}
				<footer>{@render footer()}</footer>
			{/if}
		</div>
	{/if}
</dialog>

<style>
	dialog {
		width: min(var(--dialog-width), calc(100vw - 32px));
		max-height: min(86vh, 900px);
		padding: 0;
		border: 1px solid var(--line);
		border-radius: var(--radius-lg);
		background: var(--surface);
		box-shadow: var(--shadow-raised);
		color: inherit;
	}

	dialog[open] {
		display: flex;
		animation: rise 160ms cubic-bezier(0.2, 0, 0, 1);
	}

	dialog::backdrop {
		background: rgb(20 20 26 / 28%);
		backdrop-filter: blur(2px);
	}

	.frame {
		display: flex;
		flex-direction: column;
		width: 100%;
		min-height: 0;
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-4) var(--space-4) var(--space-2) var(--space-5);
	}

	header h2 {
		font-size: var(--text-lg);
	}

	.body {
		padding: var(--space-2) var(--space-5) var(--space-5);
		overflow: auto;
		min-height: 0;
	}

	footer {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-5) var(--space-4);
		border-top: 1px solid var(--line);
	}

	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(6px) scale(0.99);
		}
	}
</style>
