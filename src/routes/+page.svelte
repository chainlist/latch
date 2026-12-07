<script lang="ts">
	import Layers from '@lucide/svelte/icons/layers';
	import Plus from '@lucide/svelte/icons/plus';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import { refreshAll } from '$app/navigation';

	import { BackendError } from '#lib/api/client.ts';
	import { loadSamples } from '#lib/api/commands.ts';
	import { count } from '#lib/domain/format.ts';
	import { relatedSubjects } from '#lib/domain/map.ts';
	import SubjectTile from '#lib/knowledge/SubjectTile.svelte';
	import { openDialog } from '#lib/shell/dialogs.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import Notice from '#lib/ui/Notice.svelte';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const map = $derived(data.map);
	const zones = $derived(map.subjects.reduce((sum, s) => sum + s.zoneCount, 0));

	let loading = $state(false);
	let failure = $state<string>();

	async function loadSampleMap() {
		loading = true;
		failure = undefined;
		try {
			await loadSamples();
			await refreshAll();
		} catch (cause) {
			failure = BackendError.from(cause).message;
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head><title>Vestige</title></svelte:head>

{#if map.subjects.length === 0}
	<EmptyState icon={Layers} title="Your knowledge map is empty">
		Capture a meeting summary, a transcript or a note. Vestige keeps the text and organizes it into
		subjects, zones and cards you can find again later.
		{#snippet actions()}
			<Button variant="primary" icon={Plus} onclick={() => openDialog('capture')}>Capture</Button>
			<Button icon={Sparkles} onclick={loadSampleMap} busy={loading}>Load sample map</Button>
		{/snippet}
	</EmptyState>
	{#if failure}<Notice tone="error">{failure}</Notice>{/if}
{:else}
	<header class="intro">
		<h1>Knowledge map</h1>
		<p class="meta">{count(map.subjects.length, 'subject')} · {count(zones, 'zone')}</p>
	</header>
	<div class="grid">
		{#each map.subjects as tile (tile.id)}
			<SubjectTile {tile} related={relatedSubjects(map, tile.id)} />
		{/each}
	</div>
{/if}

<style>
	.intro {
		display: flex;
		align-items: baseline;
		gap: var(--space-3);
		margin-bottom: var(--space-5);
	}

	/* Stable two-column grid in slot order (spec 5.6): it grows downwards. */
	.grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-5);
	}

	@media (max-width: 860px) {
		.grid {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
