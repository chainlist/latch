<script lang="ts">
	import type { Claim, EvidenceView } from '#lib/api/types.ts';
	import { count } from '#lib/domain/format.ts';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';

	import EvidenceList from './EvidenceList.svelte';
	import type { SourceRequest } from './SourceDialog.svelte';

	type Props = {
		claims: Claim[];
		/** The card's current evidence, which the claims cite by id. */
		evidence: EvidenceView[];
		onshow: (request: SourceRequest) => void;
	};

	let { claims, evidence, onshow }: Props = $props();
	/** Excerpts shown before the rest of a claim's support is folded away. */
	const SHOWN = 2;

	const cited = (claim: Claim) =>
		claim.evidenceIds
			.map((id) => evidence.find((item) => item.id === id))
			.filter((item): item is EvidenceView => item !== undefined);
</script>

<ol class="claims">
	{#each claims as claim, i (i)}
		{@const support = cited(claim)}
		<li>
			<div class="statement">
				<p>{claim.text}</p>
				<StatusBadge status={claim.epistemicStatus} quiet />
			</div>
			{#if support.length}
				<EvidenceList items={support.slice(0, SHOWN)} {onshow} />
				{#if support.length > SHOWN}
					<details>
						<summary class="meta">
							{count(support.length - SHOWN, 'more excerpt')}
						</summary>
						<EvidenceList items={support.slice(SHOWN)} {onshow} />
					</details>
				{/if}
			{/if}
		</li>
	{/each}
</ol>

<style>
	.claims {
		display: grid;
		gap: var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-2);
	}

	.statement {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.statement p {
		font-weight: 520;
	}

	summary {
		cursor: pointer;
		width: fit-content;
		padding-left: var(--space-3);
	}

	details[open] summary {
		margin-bottom: var(--space-3);
	}
</style>
