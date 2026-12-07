<script lang="ts">
	import '@fontsource-variable/inter';
	import '../app.css';

	import { afterNavigate, onNavigate } from '$app/navigation';
	import { page } from '$app/state';

	import { saveLocation } from '#lib/api/commands.ts';
	import { locationOf, zoomLevel } from '#lib/navigation/routes.ts';
	import CaptureDialog from '#lib/shell/CaptureDialog.svelte';
	import SettingsDialog from '#lib/shell/SettingsDialog.svelte';
	import TopBar from '#lib/shell/TopBar.svelte';

	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// Semantic zoom between levels: zoom in when going deeper, out when going up.
	// Focusing a card in the same zone opens its panel without a page transition.
	onNavigate((navigation) => {
		const from = navigation.from?.url;
		const to = navigation.to?.url;
		if (!document.startViewTransition || !from || !to || from.pathname === to.pathname) return;
		const delta = zoomLevel(to) - zoomLevel(from);
		document.documentElement.dataset.zoom = delta > 0 ? 'in' : delta < 0 ? 'out' : 'across';
		return new Promise((resolve) => {
			document.startViewTransition(async () => {
				resolve();
				await navigation.complete;
			});
		});
	});

	// Remember where the user is, to reopen it on the next launch.
	afterNavigate(() => {
		saveLocation(locationOf(page.params, page.url)).catch(() => {});
	});
</script>

<TopBar />
<main>
	{@render children()}
</main>
<CaptureDialog />
<SettingsDialog />

<style>
	main {
		width: 100%;
		max-width: var(--content-width);
		margin: 0 auto;
		padding: var(--space-5) var(--space-5) var(--space-7);
	}
</style>
