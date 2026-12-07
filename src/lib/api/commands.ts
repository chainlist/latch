/**
 * One typed function per backend command (src-tauri/src/commands). Nothing
 * here caches: every view asks the backend when it needs the data.
 */

import { call, progress } from './client.ts';
import type {
	CaptureInput,
	CaptureOutcome,
	CardDetail,
	Location,
	MapView,
	ProviderInput,
	ProviderView,
	RunView,
	SearchHit,
	SourceView,
	StepReport,
	SubjectView,
	VersionView,
	ZoneView
} from './types.ts';

// ---- knowledge ----------------------------------------------------------------

export const getMap = () => call<MapView>('map_get');
export const getSubject = (id: string) => call<SubjectView>('subject_get', { id });
export const getZone = (id: string) => call<ZoneView>('zone_get', { id });
export const getCard = (id: string) => call<CardDetail>('card_get', { id });
export const getCardHistory = (id: string) => call<VersionView[]>('card_history', { id });
export const getSource = (id: string, evidenceId?: string) =>
	call<SourceView>('source_get', { id, evidenceId: evidenceId ?? null });
export const search = (query: string) => call<SearchHit[]>('search', { query });

// ---- capture ------------------------------------------------------------------

/** `onStep` hears of each step of the run as it starts and as it ends. */
export const submitCapture = (input: CaptureInput, onStep: (step: StepReport) => void) =>
	call<CaptureOutcome>('capture_submit', { input, progress: progress(onStep) });
export const retryIntegration = (runId: string, onStep: (step: StepReport) => void) =>
	call<RunView>('integration_retry', { runId, progress: progress(onStep) });
export const undoIntegration = (runId: string) => call<RunView>('integration_undo', { runId });
export const latestIntegration = () => call<RunView | null>('integration_latest');
export const loadSamples = () => call<CaptureOutcome[]>('samples_load');
/** Testing only: erases every capture and all knowledge. Settings stay. */
export const eraseEverything = () => call<void>('data_erase');

// ---- settings -----------------------------------------------------------------

export const getProvider = () => call<ProviderView>('provider_get');
export const saveProvider = (input: ProviderInput) =>
	call<ProviderView>('provider_save', { input });
export const forgetProviderKey = () => call<ProviderView>('provider_forget_key');
/** Asks the provider whether the saved key and each step's model work. Sends no knowledge. */
export const checkProvider = () => call<void>('provider_check');

// ---- navigation ---------------------------------------------------------------

export const saveLocation = (location: Location) => call<void>('navigation_save', { location });
export const restoreLocation = () => call<Location>('navigation_restore');
