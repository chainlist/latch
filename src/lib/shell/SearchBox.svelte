<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import { goto } from '$app/navigation';

	import { search } from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import type { SearchHit } from '#lib/api/types.ts';
	import { subjectHref, zoneHref } from '#lib/navigation/routes.ts';
	import Loading from '#lib/ui/Loading.svelte';

	const DEBOUNCE_MS = 180;
	const MIN_LENGTH = 2;

	let input = $state('');
	let query = $state('');
	let open = $state(false);
	let active = $state(0);
	const listId = $props.id();

	// Debounce typing, then ask the backend. Results live only while shown.
	$effect(() => {
		const value = input.trim();
		const timer = setTimeout(() => (query = value.length >= MIN_LENGTH ? value : ''), DEBOUNCE_MS);
		return () => clearTimeout(timer);
	});
	const results = resource(() => (open && query ? query : null), search);
	const hits = $derived(results.data ?? []);

	function hrefOf(hit: SearchHit): string {
		if (hit.kind === 'subject') return subjectHref(hit.id);
		const zoneId = hit.zoneId ?? hit.id;
		return zoneHref(hit.subjectId, zoneId, hit.kind === 'card' ? hit.id : null);
	}

	function where(hit: SearchHit): string {
		if (hit.kind === 'subject') return 'Subject';
		if (hit.kind === 'zone') return `Zone in ${hit.subjectTitle}`;
		return `${hit.subjectTitle} / ${hit.zoneTitle ?? ''}`;
	}

	async function choose(hit: SearchHit | undefined) {
		if (!hit) return;
		open = false;
		input = '';
		await goto(hrefOf(hit));
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') active = Math.min(active + 1, hits.length - 1);
		else if (event.key === 'ArrowUp') active = Math.max(active - 1, 0);
		else if (event.key === 'Enter') void choose(hits[active]);
		else if (event.key === 'Escape') open = false;
		else return;
		event.preventDefault();
	}
</script>

<div class="search" role="search">
	<Search size={16} aria-hidden="true" />
	<input
		type="search"
		placeholder="Search the map"
		aria-label="Search subjects, zones and cards"
		role="combobox"
		aria-expanded={open && !!query}
		aria-controls={listId}
		aria-activedescendant={hits.length ? `${listId}-${active}` : undefined}
		autocomplete="off"
		spellcheck="false"
		bind:value={input}
		oninput={() => {
			open = true;
			active = 0;
		}}
		onfocus={() => (open = true)}
		onblur={() => setTimeout(() => (open = false), 120)}
		{onkeydown}
	/>
	{#if open && query}
		<div class="results" id={listId} role="listbox">
			{#if results.loading && !hits.length}
				<div class="state"><Loading label="Searching" /></div>
			{:else if results.error}
				<div class="state">{results.error.message}</div>
			{:else if !hits.length}
				<div class="state">No match for “{query}”</div>
			{:else}
				{#each hits as hit, i (`${hit.kind}-${hit.id}`)}
					<a
						id="{listId}-{i}"
						role="option"
						aria-selected={i === active}
						href={hrefOf(hit)}
						data-color={hit.colorKey}
						onmouseenter={() => (active = i)}
						onclick={() => {
							open = false;
							input = '';
						}}
					>
						<span class="swatch" aria-hidden="true"></span>
						<span class="text">
							<strong>{hit.title}</strong>
							<span class="meta">{where(hit)}</span>
							{#if hit.snippet && hit.kind === 'card'}<span class="snippet">
									{hit.snippet}
								</span>{/if}
						</span>
						{#if hit.kind === 'card'}<span class="meta kind">Card</span>{/if}
					</a>
				{/each}
			{/if}
		</div>
	{/if}
</div>

<style>
	.search {
		position: relative;
		display: flex;
		align-items: center;
		gap: var(--space-2);
		width: min(360px, 40vw);
		height: 36px;
		padding: 0 var(--space-3);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface);
		color: var(--ink-faint);
	}

	.search:focus-within {
		border-color: var(--focus);
	}

	input {
		flex: 1;
		min-width: 0;
		border: none;
		background: none;
		outline: none;
		color: var(--ink);
	}

	.results {
		position: absolute;
		top: calc(100% + 6px);
		right: 0;
		left: 0;
		z-index: 40;
		max-height: 60vh;
		overflow-y: auto;
		padding: var(--space-1);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface);
		box-shadow: var(--shadow-raised);
	}

	.state {
		padding: var(--space-3);
		font-size: var(--text-sm);
		color: var(--ink-faint);
	}

	a {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2);
		border-radius: var(--radius-sm);
		color: var(--ink);
	}

	a[aria-selected='true'] {
		background: var(--surface-muted);
	}

	.swatch {
		flex: none;
		width: 10px;
		height: 10px;
		margin-top: 4px;
		border-radius: 3px;
		background: var(--subject-fill);
		border: 1.5px solid var(--subject-stroke);
	}

	.text {
		display: grid;
		min-width: 0;
	}

	strong {
		font-weight: 560;
		font-size: var(--text-sm);
	}

	.snippet {
		font-size: var(--text-xs);
		color: var(--ink-soft);
		overflow: hidden;
		white-space: nowrap;
		text-overflow: ellipsis;
	}

	.kind {
		margin-left: auto;
	}
</style>
