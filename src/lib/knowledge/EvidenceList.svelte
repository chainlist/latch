<script lang="ts">
	import FileText from '@lucide/svelte/icons/file-text';

	import type { EvidenceView } from '#lib/api/types.ts';
	import { formatDay, joinParts } from '#lib/domain/format.ts';
	import ExternalLink from '#lib/ui/ExternalLink.svelte';

	import type { SourceRequest } from './SourceDialog.svelte';

	type Props = {
		items: EvidenceView[];
		/** Opens the full source at an excerpt. */
		onshow: (request: SourceRequest) => void;
	};

	let { items, onshow }: Props = $props();
</script>

<ul class="evidence">
	{#each items as item (item.id)}
		<li>
			<blockquote>{item.excerpt}</blockquote>
			<div class="source">
				<span class="meta">
					{joinParts([
						formatDay(item.sourceDate),
						item.sourceTitle,
						!item.locatorUrl && item.timestampLabel && `at ${item.timestampLabel}`
					])}
				</span>
				<span class="links">
					{#if item.locatorUrl}
						<ExternalLink url={item.locatorUrl} label={item.timestampLabel ?? 'Recording'} />
					{/if}
					<button
						type="button"
						class="show"
						onclick={() => onshow({ sourceId: item.sourceId, evidenceId: item.id })}
					>
						<FileText size={12} aria-hidden="true" />In source
					</button>
				</span>
			</div>
		</li>
	{/each}
</ul>

<style>
	.evidence {
		display: grid;
		gap: var(--space-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	blockquote {
		margin: 0;
		padding: var(--space-1) 0 var(--space-1) var(--space-3);
		border-left: 3px solid var(--subject-line, var(--line-strong));
		font-size: var(--text-sm);
		color: var(--ink);
	}

	.source {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-1) var(--space-3);
		margin-top: var(--space-1);
		padding-left: var(--space-3);
	}

	.links {
		display: inline-flex;
		gap: var(--space-3);
	}

	.show {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 0;
		border: none;
		background: none;
		color: var(--ink-soft);
		font-size: var(--text-xs);
		font-weight: 540;
	}

	.show:hover {
		color: var(--ink);
		text-decoration: underline;
		text-underline-offset: 2px;
	}
</style>
