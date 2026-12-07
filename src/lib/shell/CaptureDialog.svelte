<script lang="ts">
	import Cloud from '@lucide/svelte/icons/cloud';
	import HardDrive from '@lucide/svelte/icons/hard-drive';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import Settings from '@lucide/svelte/icons/settings';
	import Undo2 from '@lucide/svelte/icons/undo-2';
	import { goto, refreshAll } from '$app/navigation';

	import { BackendError } from '#lib/api/client.ts';
	import {
		getProvider,
		retryIntegration,
		submitCapture,
		undoIntegration
	} from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import type { CaptureOutcome, RunView, StepReport } from '#lib/api/types.ts';
	import { changeSummary, coverageSummary, formatDay, usageSummary } from '#lib/domain/format.ts';
	import { WARNING_KINDS } from '#lib/domain/labels.ts';
	import { distinctModels, totalUsage, withStep } from '#lib/domain/run.ts';
	import { mapHref, subjectHref } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';
	import Dialog from '#lib/ui/Dialog.svelte';
	import Field from '#lib/ui/Field.svelte';
	import Notice from '#lib/ui/Notice.svelte';

	import { closeDialog, dialogs, openDialog } from './dialogs.svelte.ts';
	import RunSteps from './RunSteps.svelte';

	const open = $derived(dialogs.open === 'capture');
	// Where the text goes, read each time the dialog opens (Settings may have changed).
	const provider = resource(
		() => (open ? 'provider' : null),
		() => getProvider()
	);

	let text = $state('');
	let title = $state('');
	let eventDate = $state('');
	let sourceUrl = $state('');
	let busy = $state(false);
	let failure = $state<string>();
	let outcome = $state.raw<CaptureOutcome>();
	let undone = $state(false);
	/** The steps of the run in progress, as the backend reports them. */
	let live = $state.raw<StepReport[]>([]);

	const run = $derived(outcome?.run ?? null);
	const subjectId = $derived(run?.summary.subjectIds[0]);
	// Shown for a failed run too: the provider bills a call it answered.
	const usage = $derived(usageSummary(totalUsage(run?.steps ?? [])));
	const tracing = $derived(busy && live.length > 0);
	const onStep = (step: StepReport) => (live = withStep(live, step));

	function reset() {
		text = title = eventDate = sourceUrl = '';
		failure = outcome = undefined;
		undone = false;
	}

	function close() {
		closeDialog();
		reset();
	}

	/** Runs a backend action, shows its failure, refreshes the visible view. */
	async function act(work: () => Promise<void>) {
		busy = true;
		failure = undefined;
		try {
			await work();
			await refreshAll();
		} catch (cause) {
			failure = BackendError.from(cause).message;
		} finally {
			busy = false;
			live = [];
		}
	}

	const submit = (event: SubmitEvent) => {
		event.preventDefault();
		return act(async () => {
			outcome = await submitCapture(
				{
					text,
					title: title.trim() || undefined,
					eventDate: eventDate || undefined,
					sourceUrl: sourceUrl.trim() || undefined
				},
				onStep
			);
		});
	};

	const retry = (failed: RunView) =>
		act(async () => {
			const next = await retryIntegration(failed.id, onStep);
			outcome = outcome && { ...outcome, run: next };
		});

	const undo = (completed: RunView) =>
		act(async () => {
			await undoIntegration(completed.id);
			undone = true;
			// The subjects of the undone run may no longer exist.
			await goto(mapHref());
		});

	async function openSubject(id: string) {
		close();
		await goto(subjectHref(id));
	}
</script>

<Dialog {open} title="Capture" width="680px" onclose={close}>
	{#if !outcome}
		<form id="capture-form" onsubmit={submit}>
			<Field label="Text to capture" hideLabel>
				<textarea
					bind:value={text}
					rows="12"
					placeholder="Paste a meeting summary, a transcript or a note. Vestige keeps the text as it is and organizes it into the map."
					required
					disabled={busy}></textarea>
			</Field>
			<details>
				<summary>Optional details</summary>
				<div class="details">
					<Field label="Title">
						<input bind:value={title} maxlength="120" disabled={busy} />
					</Field>
					<Field label="Date">
						<input type="date" bind:value={eventDate} disabled={busy} />
					</Field>
					<Field label="Source link" wide>
						<input type="url" bind:value={sourceUrl} placeholder="https://" disabled={busy} />
					</Field>
				</div>
			</details>
			{#if provider.data}
				<p class="destination meta">
					{#if provider.data.kind === 'openai'}
						<Cloud size={14} aria-hidden="true" />
						<span>
							Sent to OpenAI ({distinctModels(provider.data.models).join(', ')}) to be organized.
							{#if busy}This can take a minute for a long text.{/if}
						</span>
					{:else}
						<HardDrive size={14} aria-hidden="true" />
						<span>No provider is set up: the text is only saved on this computer.</span>
					{/if}
					<button
						type="button"
						class="change"
						onclick={() => openDialog('settings')}
						disabled={busy}
					>
						{provider.data.kind === 'openai' ? 'Change' : 'Set up'}
					</button>
				</p>
			{/if}
			{#if tracing}<RunSteps steps={live} />{/if}
		</form>
	{:else if outcome.duplicate}
		<Notice>
			This text was already captured. Nothing changed.
			{#if run}<span class="meta">
					Last integration {formatDay(run.createdAt)}: {run.status}.
				</span>{/if}
		</Notice>
	{:else if undone}
		<Notice>The integration was undone. The captured text is kept.</Notice>
	{:else if tracing}
		<RunSteps steps={live} />
	{:else if run?.status === 'completed'}
		{@const coverage = coverageSummary(run.coverage)}
		<Notice tone="success">
			<strong>Integrated.</strong>
			{changeSummary(run.summary)}
			{#if coverage}<span class="coverage">Knowledge in the text: {coverage}.</span>{/if}
			{#if usage}<span class="usage">This capture used {usage}.</span>{/if}
		</Notice>
		{#if run.steps.length}<div class="trace"><RunSteps steps={run.steps} /></div>{/if}
		{#if run.warnings.length}
			<section class="report" aria-labelledby="warnings-title">
				<h3 id="warnings-title">Worth a look</h3>
				<ul>
					{#each run.warnings as warning, i (i)}
						<li><strong>{WARNING_KINDS[warning.kind]}.</strong> {warning.message}</li>
					{/each}
				</ul>
			</section>
		{/if}
		{#if run.ignored.length}
			<details class="report">
				<summary>Left out on purpose ({run.ignored.length})</summary>
				<ul>
					{#each run.ignored as entry (entry.knowledgeId)}
						<li>
							<blockquote>{entry.quote}</blockquote>
							{#if entry.reason}<p class="meta">{entry.reason}</p>{/if}
						</li>
					{/each}
				</ul>
			</details>
		{/if}
	{:else if run?.status === 'failed'}
		<Notice tone="error">
			<strong>The text is saved, but it could not be integrated.</strong>
			<!-- The failed step shows the reason below; a run without steps shows it here. -->
			{#if !run.steps.some((step) => step.error)}<p class="reason">{run.error}</p>{/if}
			{#if usage}<p class="usage">The provider still billed this attempt: {usage}.</p>{/if}
		</Notice>
		{#if run.steps.length}<div class="trace"><RunSteps steps={run.steps} /></div>{/if}
	{/if}

	{#if failure}
		<div class="failure"><Notice tone="error">{failure}</Notice></div>
	{/if}

	{#snippet footer()}
		{#if !outcome}
			<Button variant="ghost" onclick={close} disabled={busy}>Cancel</Button>
			<Button variant="primary" type="submit" form="capture-form" {busy} disabled={!text.trim()}>
				{busy ? 'Integrating' : 'Capture'}
			</Button>
		{:else}
			{#if run?.status === 'failed'}
				<Button
					variant="ghost"
					icon={Settings}
					onclick={() => openDialog('settings')}
					disabled={busy}
				>
					Settings
				</Button>
				<Button icon={RotateCw} onclick={() => retry(run)} {busy}>Retry</Button>
			{/if}
			{#if run?.status === 'completed' && !undone && !outcome.duplicate}
				<Button variant="danger" icon={Undo2} onclick={() => undo(run)} {busy}>Undo</Button>
			{/if}
			<Button variant="ghost" onclick={reset} disabled={busy}>Capture another</Button>
			{#if subjectId && !undone && run?.status === 'completed'}
				<Button variant="primary" onclick={() => openSubject(subjectId)}>Open subject</Button>
			{:else}
				<Button variant="primary" onclick={close}>Done</Button>
			{/if}
		{/if}
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--space-3);
	}

	summary {
		cursor: pointer;
		font-size: var(--text-sm);
		color: var(--ink-soft);
	}

	.details {
		display: grid;
		grid-template-columns: 2fr 1fr;
		gap: var(--space-3);
		margin-top: var(--space-3);
	}

	.destination {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.change {
		margin-left: auto;
		padding: 0;
		border: none;
		background: none;
		color: var(--focus);
		font-size: var(--text-xs);
		font-weight: 560;
	}

	.change:hover:not(:disabled) {
		text-decoration: underline;
		text-underline-offset: 2px;
	}

	.reason {
		margin-top: var(--space-1);
	}

	.coverage,
	.usage {
		display: block;
		margin-top: var(--space-1);
	}

	.usage {
		font-size: var(--text-xs);
		color: var(--ink-soft);
	}

	.report {
		display: grid;
		gap: var(--space-2);
		margin-top: var(--space-3);
		font-size: var(--text-sm);
	}

	.report h3 {
		font-size: var(--text-sm);
		font-weight: 600;
	}

	.report ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	details.report ul {
		margin-top: var(--space-2);
	}

	.report blockquote {
		margin: 0;
		padding-left: var(--space-3);
		border-left: 3px solid var(--line-strong);
	}

	.failure,
	.trace {
		margin-top: var(--space-3);
	}
</style>
