<script lang="ts">
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';

	let { label = 'Loading' }: { label?: string } = $props();
</script>

<span class="loading" role="status">
	<LoaderCircle size={16} aria-hidden="true" />
	<span>{label}</span>
</span>

<style>
	.loading {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--ink-faint);
		font-size: var(--text-sm);
	}

	.loading :global(svg) {
		animation: spin 900ms linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
