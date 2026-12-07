/**
 * One typed function per backend command (src-tauri/src/commands). Nothing
 * here caches: every view asks the backend when it needs the data.
 */

import { call } from './client.ts';
import type {
	CaptureInput,
	CaptureOutcome,
	CardDetail,
	Location,
	MapView,
	RunView,
	SearchHit,
	SourceView,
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

export const submitCapture = (input: CaptureInput) =>
	call<CaptureOutcome>('capture_submit', { input });
export const retryIntegration = (runId: string) => call<RunView>('integration_retry', { runId });
export const undoIntegration = (runId: string) => call<RunView>('integration_undo', { runId });
export const latestIntegration = () => call<RunView | null>('integration_latest');
export const loadSamples = () => call<CaptureOutcome[]>('samples_load');

// ---- navigation ---------------------------------------------------------------

export const saveLocation = (location: Location) => call<void>('navigation_save', { location });
export const restoreLocation = () => call<Location>('navigation_restore');
