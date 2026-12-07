<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';

	import { getCardHistory } from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import { count, formatDay, joinParts } from '#lib/domain/format.ts';
	import { LIFECYCLE_STATUSES } from '#lib/domain/labels.ts';
	import Loading from '#lib/ui/Loading.svelte';
	import Notice from '#lib/ui/Notice.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';

	let { cardId, revision }: { cardId: string; revision: number } = $props();

	// Collapsed by default (spec 5.4): history is only read once opened.
	let open = $state(false);
	const history = resource(
		() => (open ? cardId : null),
		(id) => getCardHistory(id)
	);
</script>

<details bind:open>
	<summary>
		<ChevronRight size={14} aria-hidden="true" />
		History
		<span class="meta">{count(revision, 'revision')}</span>
	</summary>
	{#if history.loading}
		<Loading />
	{:else if history.error}
		<Notice tone="error">{history.error.message}</Notice>
	{:else if history.data}
		<ol>
			{#each history.data as version (version.revision)}
				<li class:current={version.isCurrent}>
					<div class="line">
						<strong>Revision {version.revision}</strong>
						<StatusBadge status={version.epistemicStatus} />
						<span class="meta">
							{joinParts([
								// Revisions are immutable: an older one is superseded by
								// the next, whatever its lifecycle was when written.
								LIFECYCLE_STATUSES[version.isCurrent ? version.lifecycleStatus : 'superseded'],
								formatDay(version.createdAt),
								count(version.evidenceCount, 'excerpt')
							])}
						</span>
					</div>
					<p class="title">{version.title}</p>
					<p class="summary">{version.summary}</p>
					{#if version.reason}<p class="reason">Why it changed: {version.reason}</p>{/if}
				</li>
			{/each}
		</ol>
	{/if}
</details>

<style>
	summary {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		cursor: pointer;
		list-style: none;
		font-weight: 600;
		font-size: var(--text-sm);
	}

	summary::-webkit-details-marker {
		display: none;
	}

	summary :global(svg) {
		transition: transform 120ms;
	}

	details[open] summary :global(svg) {
		transform: rotate(90deg);
	}

	ol {
		display: grid;
		gap: var(--space-3);
		margin: var(--space-3) 0 0;
		padding: 0;
		list-style: none;
	}

	li {
		padding: var(--space-3);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface-muted);
	}

	li.current {
		background: var(--surface);
	}

	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.title {
		margin-top: var(--space-2);
		font-weight: 560;
	}

	.summary,
	.reason {
		margin-top: 2px;
		font-size: var(--text-sm);
		color: var(--ink-soft);
	}

	.reason {
		font-style: italic;
	}
</style>
