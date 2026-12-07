<script lang="ts">
	import KeyRound from '@lucide/svelte/icons/key-round';
	import Trash from '@lucide/svelte/icons/trash';
	import { goto, refreshAll } from '$app/navigation';

	import { BackendError } from '#lib/api/client.ts';
	import {
		checkProvider,
		eraseEverything,
		forgetProviderKey,
		getProvider,
		saveProvider
	} from '#lib/api/commands.ts';
	import { resource } from '#lib/api/resource.svelte.ts';
	import type { ProviderKind, ProviderView, StepModels } from '#lib/api/types.ts';
	import { PIPELINE_STEP_ORDER, PIPELINE_STEPS, PROVIDERS } from '#lib/domain/labels.ts';
	import { mapHref } from '#lib/navigation/routes.ts';
	import Button from '#lib/ui/Button.svelte';
	import Dialog from '#lib/ui/Dialog.svelte';
	import ExternalLink from '#lib/ui/ExternalLink.svelte';
	import Field from '#lib/ui/Field.svelte';
	import Loading from '#lib/ui/Loading.svelte';
	import Notice from '#lib/ui/Notice.svelte';

	import { closeDialog, dialogs } from './dialogs.svelte.ts';

	const KEYS_PAGE = 'https://platform.openai.com/api-keys';
	const KINDS = Object.keys(PROVIDERS) as ProviderKind[];

	const open = $derived(dialogs.open === 'settings');
	const loaded = resource(
		() => (open ? 'provider' : null),
		() => getProvider()
	);
	/** The answer of the last save or key removal: newer than `loaded`. */
	let latest = $state.raw<ProviderView>();
	const current = $derived(latest ?? loaded.data);

	// The form starts from the saved settings each time they are loaded.
	let kind = $state<ProviderKind>('none');
	let models = $state<StepModels>({ extraction: '', integration: '', visuals: '' });
	let apiKey = $state('');
	$effect(() => {
		if (!loaded.data) return;
		kind = loaded.data.kind;
		models = { ...loaded.data.models };
	});

	let busy = $state(false);
	let failure = $state<string>();
	let result = $state<{ tone: 'success' | 'error'; text: string }>();
	/** The erase button asks once more before erasing. */
	let confirmingErase = $state(false);

	const needsKey = $derived(kind === 'openai' && !current?.hasKey && !apiKey.trim());

	function close() {
		closeDialog();
		latest = failure = result = undefined;
		apiKey = '';
		confirmingErase = false;
	}

	async function act(work: () => Promise<void>) {
		busy = true;
		failure = result = undefined;
		try {
			await work();
		} catch (cause) {
			failure = BackendError.from(cause).message;
		} finally {
			busy = false;
		}
	}

	/** Saves, then for OpenAI checks the key and each model (only they are sent). */
	const save = (event: SubmitEvent) => {
		event.preventDefault();
		return act(async () => {
			latest = await saveProvider({
				kind,
				models: $state.snapshot(models),
				apiKey: apiKey.trim() || undefined
			});
			apiKey = '';
			if (kind !== 'openai') {
				result = { tone: 'success', text: 'Saved. Captures stay on this computer.' };
				return;
			}
			try {
				await checkProvider();
				result = { tone: 'success', text: 'Saved. OpenAI accepted the key and every model.' };
			} catch (cause) {
				result = {
					tone: 'error',
					text: `Saved, but the check failed. ${BackendError.from(cause).message}`
				};
			}
		});
	};

	const forget = () =>
		act(async () => {
			latest = await forgetProviderKey();
			result = { tone: 'success', text: 'The saved key was removed from this computer.' };
		});

	// Testing only: remove with the `data_erase` command once testing is over.
	function askToErase() {
		confirmingErase = true;
		failure = result = undefined;
	}

	const erase = () =>
		act(async () => {
			await eraseEverything();
			confirmingErase = false;
			result = { tone: 'success', text: 'Everything was erased. The map is empty.' };
			await goto(mapHref());
			await refreshAll();
		});
</script>

<Dialog {open} title="Settings" width="620px" onclose={close}>
	{#if !current}
		{#if loaded.error}
			<Notice tone="error">{loaded.error.message}</Notice>
		{:else}
			<Loading />
		{/if}
	{:else}
		<form id="settings-form" onsubmit={save}>
			<fieldset>
				<legend>Organizing captures</legend>
				<p class="meta">
					A provider reads each capture and proposes how to file it on the map. Vestige checks every
					proposal before applying it.
				</p>
				<div class="choices">
					{#each KINDS as option (option)}
						<label class="choice" class:selected={kind === option}>
							<input
								type="radio"
								name="provider"
								value={option}
								bind:group={kind}
								disabled={busy}
							/>
							<span>
								<strong>{PROVIDERS[option].label}</strong>
								<span class="meta">{PROVIDERS[option].description}</span>
							</span>
						</label>
					{/each}
				</div>
			</fieldset>

			{#if kind === 'openai'}
				<div class="openai">
					<fieldset>
						<legend>Model for each step</legend>
						<p class="meta">
							Any model your OpenAI account can use. Extracting and drawing are simpler work than
							integrating, so a cheaper model does them well.
						</p>
						<div class="models">
							{#each PIPELINE_STEP_ORDER as step (step)}
								<Field label={PIPELINE_STEPS[step].model}>
									<input
										bind:value={models[step]}
										list="openai-models"
										required
										spellcheck="false"
										autocomplete="off"
										disabled={busy}
									/>
								</Field>
							{/each}
						</div>
						<datalist id="openai-models">
							{#each current.suggestedModels as name (name)}<option value={name}></option>{/each}
						</datalist>
					</fieldset>
					<Field
						label="API key"
						hint="Kept in the system credential store, never in Vestige's data or shown again."
					>
						<input
							type="password"
							bind:value={apiKey}
							placeholder={current.hasKey
								? `Saved key ${current.keyHint}. Paste a new one to replace it.`
								: 'sk-...'}
							spellcheck="false"
							autocomplete="off"
							disabled={busy}
						/>
					</Field>
					<div class="key-actions">
						<ExternalLink url={KEYS_PAGE} label="Create a key on OpenAI" />
						{#if current.hasKey}
							<Button variant="ghost" size="sm" icon={KeyRound} onclick={forget} disabled={busy}>
								Remove saved key
							</Button>
						{/if}
					</div>
					<Notice>Only capture material you are allowed to share with OpenAI.</Notice>
				</div>
			{/if}
		</form>

		<section class="testing" aria-labelledby="testing-title">
			<h3 id="testing-title">Testing</h3>
			<p class="meta">
				Erase every capture and all knowledge to start again from an empty map. Settings and the
				saved key stay. This cannot be undone.
			</p>
			<div class="erase">
				{#if confirmingErase}
					<span class="confirm">Erase everything for good?</span>
					<Button
						variant="ghost"
						size="sm"
						onclick={() => (confirmingErase = false)}
						disabled={busy}
					>
						Keep it
					</Button>
					<Button variant="danger" size="sm" icon={Trash} onclick={erase} {busy}>
						Erase everything
					</Button>
				{:else}
					<Button variant="danger" size="sm" icon={Trash} onclick={askToErase} disabled={busy}>
						Erase all knowledge and captures
					</Button>
				{/if}
			</div>
		</section>
	{/if}

	{#if result}
		<div class="outcome"><Notice tone={result.tone}>{result.text}</Notice></div>
	{/if}
	{#if failure}
		<div class="outcome"><Notice tone="error">{failure}</Notice></div>
	{/if}

	{#snippet footer()}
		<Button variant="ghost" onclick={close} disabled={busy}>Close</Button>
		<Button
			variant="primary"
			type="submit"
			form="settings-form"
			{busy}
			disabled={!current || needsKey}
			title={needsKey ? 'Paste an API key first' : undefined}
		>
			{busy ? 'Saving' : 'Save'}
		</Button>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}

	fieldset {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		border: none;
	}

	legend {
		margin-bottom: var(--space-1);
		font-weight: 620;
	}

	.choices {
		display: grid;
		gap: var(--space-2);
	}

	.choice {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border: 1px solid var(--line);
		border-radius: var(--radius);
		background: var(--surface);
		cursor: pointer;
	}

	.choice.selected {
		border-color: var(--focus);
		background: color-mix(in srgb, var(--focus) 5%, var(--surface));
	}

	.choice input {
		margin-top: 3px;
		accent-color: var(--focus);
	}

	.choice > span {
		display: grid;
		gap: 2px;
	}

	.openai {
		display: grid;
		gap: var(--space-3);
	}

	.models {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: var(--space-3);
	}

	.key-actions {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.outcome {
		margin-top: var(--space-3);
	}

	.testing {
		display: grid;
		gap: var(--space-2);
		margin-top: var(--space-5);
		padding-top: var(--space-4);
		border-top: 1px solid var(--line);
	}

	.testing h3 {
		font-weight: 620;
	}

	.erase {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.confirm {
		margin-right: auto;
		font-size: var(--text-sm);
		font-weight: 560;
	}
</style>
