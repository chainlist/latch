<script lang="ts">
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';

	import { hostOf, isWebLink, openExternal } from '#lib/api/external.ts';

	let { url, label }: { url: string; label?: string } = $props();
</script>

{#if isWebLink(url)}
	<button type="button" class="link" title={url} onclick={() => openExternal(url)}>
		{label ?? hostOf(url)}<ExternalLinkIcon size={12} aria-hidden="true" />
	</button>
{/if}

<style>
	.link {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 0;
		border: none;
		background: none;
		color: var(--focus);
		font-size: var(--text-xs);
		font-weight: 540;
	}

	.link:hover {
		text-decoration: underline;
		text-underline-offset: 2px;
	}
</style>
