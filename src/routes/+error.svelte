<script lang="ts">
	import House from '@lucide/svelte/icons/house';
	import MapIcon from '@lucide/svelte/icons/map';
	import { page } from '$app/state';

	import { mapHref } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';

	const missing = $derived(page.status === 404);
</script>

<EmptyState
	icon={MapIcon}
	title={missing ? 'This place is no longer on the map' : 'Something went wrong'}
>
	{missing
		? 'It may have been undone or reorganized. The rest of the map is unchanged.'
		: (page.error?.message ?? 'Unknown error')}
	{#snippet actions()}
		<Button variant="primary" icon={House} href={mapHref()}>Back to the map</Button>
	{/snippet}
</EmptyState>
