<script lang="ts">
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import House from '@lucide/svelte/icons/house';
	import Plus from '@lucide/svelte/icons/plus';
	import Settings from '@lucide/svelte/icons/settings';
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';

	import { mapHref, subjectHref, zoomLevel } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';

	import { openDialog } from './dialogs.svelte.ts';
	import SearchBox from './SearchBox.svelte';

	const ZOOM_LABELS = ['Map', 'Subject', 'Zone', 'Card'];

	const level = $derived(zoomLevel(page.url));

	// How far into this session's history we are: Back leaves the app at 0,
	// so it goes one level up instead.
	let position = $state(0);
	afterNavigate((navigation) => {
		if (navigation.type === 'enter') return;
		if (navigation.type === 'popstate') position = Math.max(0, position + (navigation.delta ?? -1));
		else if (!navigation.willUnload) position += 1;
	});

	function back() {
		if (position > 0) {
			history.back();
			return;
		}
		const subjectId = page.params.subjectId;
		void goto(level > 2 && subjectId ? subjectHref(subjectId) : mapHref());
	}
</script>

<header class="topbar">
	<div class="left">
		<a class="brand" href={mapHref()} aria-label="Vestige, global map">
			<span class="mark" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
			Vestige
		</a>
		<nav class="nav" aria-label="Map navigation">
			<Button
				variant="ghost"
				size="sm"
				icon={House}
				href={mapHref()}
				aria-label="Home"
				title="Home"
			/>
			<Button
				variant="ghost"
				size="sm"
				icon={ArrowLeft}
				onclick={back}
				disabled={level === 1 && position === 0}
				aria-label="Back"
				title="Back"
			/>
		</nav>
		<span class="zoom" title="Semantic zoom level">
			Level {level} <span class="meta">{ZOOM_LABELS[level - 1]}</span>
		</span>
	</div>
	<div class="right">
		<SearchBox />
		<Button
			variant="ghost"
			icon={Settings}
			onclick={() => openDialog('settings')}
			aria-label="Settings"
			title="Settings"
		/>
		<Button variant="primary" icon={Plus} onclick={() => openDialog('capture')}>Capture</Button>
	</div>
</header>

<style>
	.topbar {
		position: sticky;
		top: 0;
		z-index: 30;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		height: var(--topbar-height);
		padding: 0 var(--space-5);
		border-bottom: 1px solid var(--line);
		background: color-mix(in srgb, var(--bg) 88%, transparent);
		backdrop-filter: blur(10px);
		view-transition-name: topbar;
	}

	.left,
	.right {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		min-width: 0;
	}

	.brand {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-weight: 680;
		font-size: var(--text-lg);
		letter-spacing: -0.01em;
	}

	.mark {
		display: grid;
		grid-template-columns: repeat(2, 8px);
		gap: 2px;
	}

	.mark i {
		width: 8px;
		height: 8px;
		border-radius: 2.5px;
	}
	.mark i:nth-child(1) {
		background: #9975cc;
	}
	.mark i:nth-child(2) {
		background: #5795dc;
	}
	.mark i:nth-child(3) {
		background: #d99a43;
	}
	.mark i:nth-child(4) {
		background: #28a77c;
	}

	.nav {
		display: flex;
		gap: 2px;
	}

	.zoom {
		display: inline-flex;
		align-items: baseline;
		gap: var(--space-1);
		padding: 2px var(--space-3);
		border: 1px solid var(--line);
		border-radius: 999px;
		background: var(--surface);
		font-size: var(--text-xs);
		font-weight: 600;
		white-space: nowrap;
	}

	@media (max-width: 760px) {
		.zoom {
			display: none;
		}
	}
</style>
