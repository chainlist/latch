<script lang="ts">
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import Undo2 from '@lucide/svelte/icons/undo-2';
	import { goto, refreshAll } from '$app/navigation';

	import { BackendError } from '#lib/api/client.ts';
	import { retryIntegration, submitCapture, undoIntegration } from '#lib/api/commands.ts';
	import type { CaptureOutcome, RunView } from '#lib/api/types.ts';
	import { changeSummary, formatDay } from '#lib/domain/format.ts';
	import { mapHref, subjectHref } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';
	import Dialog from '#lib/ui/Dialog.svelte';
	import Notice from '#lib/ui/Notice.svelte';

	import { capture, closeCapture } from './capture.svelte.ts';

	let text = $state('');
	let title = $state('');
	let eventDate = $state('');
	let sourceUrl = $state('');
	let busy = $state(false);
	let failure = $state<string>();
	let outcome = $state.raw<CaptureOutcome>();
	let undone = $state(false);

	const run = $derived(outcome?.run ?? null);
	const subjectId = $derived(run?.summary.subjectIds[0]);

	function reset() {
		text = title = eventDate = sourceUrl = '';
		failure = outcome = undefined;
		undone = false;
	}

	function close() {
		closeCapture();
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
		}
	}

	const submit = (event: SubmitEvent) => {
		event.preventDefault();
		return act(async () => {
			outcome = await submitCapture({
				text,
				title: title.trim() || undefined,
				eventDate: eventDate || undefined,
				sourceUrl: sourceUrl.trim() || undefined
			});
		});
	};

	const retry = (failed: RunView) =>
		act(async () => {
			const next = await retryIntegration(failed.id);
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

<Dialog open={capture.open} title="Capture" width="680px" onclose={close}>
	{#if !outcome}
		<form id="capture-form" onsubmit={submit}>
			<label class="field">
				<span class="visually-hidden">Text to capture</span>
				<textarea
					bind:value={text}
					rows="12"
					placeholder="Paste a meeting summary, a transcript or a note. Vestige keeps the text as it is and organizes it into the map."
					required
					disabled={busy}></textarea>
			</label>
			<details>
				<summary>Optional details</summary>
				<div class="details">
					<label class="field">
						<span>Title</span>
						<input bind:value={title} maxlength="120" disabled={busy} />
					</label>
					<label class="field">
						<span>Date</span>
						<input type="date" bind:value={eventDate} disabled={busy} />
					</label>
					<label class="field wide">
						<span>Source link</span>
						<input type="url" bind:value={sourceUrl} placeholder="https://" disabled={busy} />
					</label>
				</div>
			</details>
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
	{:else if run?.status === 'completed'}
		<Notice tone="success">
			<strong>Integrated.</strong>
			{changeSummary(run.summary)}
		</Notice>
	{:else if run?.status === 'failed'}
		<Notice tone="error">
			<strong>The text is saved, but it could not be integrated.</strong>
			<p class="reason">{run.error}</p>
		</Notice>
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

	.field {
		display: grid;
		gap: var(--space-1);
		font-size: var(--text-sm);
		font-weight: 560;
		color: var(--ink-soft);
	}

	textarea,
	input {
		width: 100%;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--line-strong);
		border-radius: var(--radius);
		background: var(--surface);
		font-weight: 400;
		color: var(--ink);
	}

	textarea {
		resize: vertical;
		min-height: 180px;
		line-height: 1.5;
	}

	textarea:focus,
	input:focus {
		outline: 2px solid color-mix(in srgb, var(--focus) 40%, transparent);
		border-color: var(--focus);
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

	.wide {
		grid-column: 1 / -1;
	}

	.reason {
		margin-top: var(--space-1);
	}

	.failure {
		margin-top: var(--space-3);
	}
</style>
