<script lang="ts">
	import type { RelatedCard } from '#lib/api/types.ts';
	import { relationLabel } from '#lib/domain/labels.ts';
	import { placeHref } from '#lib/navigation/routes.ts';
	import Chip from '#lib/ui/Chip.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import TypeIcon from '#lib/ui/TypeIcon.svelte';

	let { items }: { items: RelatedCard[] } = $props();
</script>

<ul class="related">
	{#each items as item (`${item.id}-${item.kind}-${item.outgoing}`)}
		<li data-color={item.home.colorKey}>
			<span class="kind" class:inferred={item.inferred}>
				{relationLabel(item.kind, item.outgoing)}{item.inferred ? ' (inferred)' : ''}
			</span>
			<a href={placeHref(item.home, item.id)} title={item.rationale ?? undefined}>
				<TypeIcon type={item.type} size={14} />
				<span class="title">{item.title}</span>
			</a>
			{#each item.excerpts as excerpt, i (i)}
				<blockquote>{excerpt}</blockquote>
			{/each}
			<span class="where">
				<Chip color={item.home.colorKey}>{item.home.subjectTitle} / {item.home.zoneTitle}</Chip>
				<StatusBadge status={item.epistemicStatus} quiet />
			</span>
		</li>
	{/each}
</ul>

<style>
	.related {
		display: grid;
		gap: var(--space-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: 2px;
	}

	.kind {
		font-size: var(--text-xs);
		font-weight: 560;
		color: var(--ink-faint);
	}

	.kind.inferred {
		font-style: italic;
	}

	a {
		display: inline-flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-weight: 560;
	}

	a:hover .title {
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	blockquote {
		margin: 2px 0 2px 22px;
		padding-left: var(--space-2);
		border-left: 2px solid var(--subject-line, var(--line));
		font-size: var(--text-xs);
		color: var(--ink-soft);
	}

	.where {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding-left: 22px;
	}
</style>
