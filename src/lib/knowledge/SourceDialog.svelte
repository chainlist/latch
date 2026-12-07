<script lang="ts" module>
	export interface SourceRequest {
		sourceId: string;
		evidenceId?: string;
	}
</script>

<script lang="ts">
	import { getSource } from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import { formatDay, joinParts } from '#lib/domain/format.ts';
	import Dialog from '#lib/ui/Dialog.svelte';
	import ExternalLink from '#lib/ui/ExternalLink.svelte';
	import Loading from '#lib/ui/Loading.svelte';
	import Notice from '#lib/ui/Notice.svelte';

	type Props = {
		/** The source to show; `null` keeps the dialog closed. */
		request: SourceRequest | null;
		onclose: () => void;
	};

	let { request, onclose }: Props = $props();

	// The raw text is fetched when the dialog opens and released when it closes.
	const source = resource(
		() => request,
		(r) => getSource(r.sourceId, r.evidenceId)
	);

	function reveal(node: HTMLElement) {
		node.scrollIntoView({ block: 'center' });
	}
</script>

<Dialog open={request !== null} title="Original source" width="760px" {onclose}>
	{#if source.loading}
		<Loading />
	{:else if source.error}
		<Notice tone="error">{source.error.message}</Notice>
	{:else if source.data}
		{@const data = source.data}
		<div class="head">
			<strong>{data.title ?? 'Untitled capture'}</strong>
			<span class="meta">
				{joinParts([
					data.eventDate && formatDay(data.eventDate),
					`captured ${formatDay(data.capturedAt)}`
				])}
			</span>
			{#if data.sourceUrl}<ExternalLink url={data.sourceUrl} />{/if}
		</div>
		<pre class="text">{data.before}{#if data.highlight}<mark use:reveal>{data.highlight}</mark
				>{/if}{data.after}</pre>
	{/if}
</Dialog>

<style>
	.head {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-2) var(--space-3);
		margin-bottom: var(--space-3);
	}

	.text {
		margin: 0;
		padding: var(--space-4);
		max-height: 60vh;
		overflow: auto;
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface-muted);
		font-family: inherit;
		font-size: var(--text-sm);
		line-height: 1.6;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}

	mark {
		padding: 1px 0;
		border-radius: 3px;
		background: color-mix(in srgb, var(--state-unresolved) 28%, white);
		color: inherit;
	}
</style>
