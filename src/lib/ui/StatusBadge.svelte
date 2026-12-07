<script lang="ts">
	import type { EpistemicStatus } from '#lib/api/types.ts';
	import { EPISTEMIC_STATUSES } from '#lib/domain/labels.ts';

	type Props = {
		status: EpistemicStatus;
		/** Hides the default "reported" state, which needs no badge in lists. */
		quiet?: boolean;
	};

	let { status, quiet = false }: Props = $props();
	const words = $derived(EPISTEMIC_STATUSES[status]);
</script>

{#if !(quiet && status === 'reported')}
	<span class="badge" style:--state="var(--state-{status})" title={words.hint}>
		<span class="dot" aria-hidden="true"></span>{words.label}
	</span>
{/if}

<style>
	.badge {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 1px var(--space-2);
		border-radius: 999px;
		background: color-mix(in srgb, var(--state) 10%, white);
		color: color-mix(in srgb, var(--state) 85%, black);
		font-size: var(--text-xs);
		font-weight: 560;
		line-height: 18px;
		white-space: nowrap;
	}

	.dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--state);
	}
</style>
