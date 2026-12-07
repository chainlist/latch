/**
 * Shapes returned by the backend commands. They mirror the Rust read models
 * in src-tauri/src/query and src-tauri/src/integration/pipeline.rs: change
 * both sides together.
 */

export type CardType =
	'fact' | 'decision' | 'mechanism' | 'question' | 'action' | 'risk' | 'reference';

export type EpistemicStatus = 'reported' | 'agreed' | 'proposed' | 'unresolved' | 'disputed';
export type LifecycleStatus = 'active' | 'superseded' | 'archived';
export type ActionStatus = 'unknown' | 'open' | 'done' | 'cancelled';
export type RelationKind =
	'related_to' | 'depends_on' | 'explains' | 'contradicts' | 'supersedes' | 'part_of' | 'mitigates';
export type RunStatus = 'queued' | 'processing' | 'completed' | 'failed' | 'undone';
export type VisualType =
	'architecture' | 'flow' | 'hierarchy' | 'state_machine' | 'comparison' | 'timeline' | 'metric';
export type VisualScope = 'subject' | 'zone' | 'card';
export type VisualState = 'current' | 'target' | 'planned' | 'historical' | 'unspecified';
export type CoverageDisposition = 'created' | 'integrated' | 'already_known' | 'ignored';
export type WarningKind = 'potential_duplicate' | 'insufficient_context' | 'conflict' | 'ambiguity';
/** The three provider calls of a run, in order. */
export type PipelineStep = 'extraction' | 'integration' | 'visuals';
export type StepStatus = 'running' | 'done' | 'skipped' | 'failed';
export type SearchKind = 'subject' | 'zone' | 'card';

// ---- payload ---------------------------------------------------------------

/** One assertion with its own status and the excerpts that support it. */
export interface Claim {
	text: string;
	epistemicStatus: EpistemicStatus;
	/** Ids of the card's current evidence (`CardDetail.evidence`). */
	evidenceIds: string[];
}

export interface ActionDetails {
	/** People or teams exactly as the source names them. */
	assignees: string[];
	dueDate: string | null;
	/** A relative or ambiguous date as written ("next sprint"). */
	dueDateText: string | null;
	status: ActionStatus;
}

export interface CardPayload {
	rationale?: string;
	claims: Claim[];
	action?: ActionDetails;
}

// ---- visuals -----------------------------------------------------------------

export interface VisualNode {
	id: string;
	label: string;
	knowledgeRefs: string[];
}

export interface VisualEdge {
	source: string;
	target: string;
	label: string | null;
	directed: boolean;
	/** A link the model inferred rather than one the source states. */
	inferred: boolean;
	knowledgeRefs: string[];
}

export interface VisualGroup {
	id: string;
	label: string;
	nodeIds: string[];
	knowledgeRefs: string[];
}

/** One row of a data visual; `series` names the column of a comparison. */
export interface VisualDatum {
	label: string;
	series: string | null;
	value: number | null;
	unit: string | null;
	date: string | null;
	text: string | null;
	knowledgeRefs: string[];
}

/** A card a visual refers to: enough to label it and open it. */
export interface VisualCard {
	id: string;
	type: CardType;
	title: string;
	epistemicStatus: EpistemicStatus;
	zoneId: string;
	subjectId: string;
}

/** The current revision of a visual, drawn by the app's own components. */
export interface VisualView {
	id: string;
	revision: number;
	scope: VisualScope;
	title: string;
	type: VisualType;
	state: VisualState;
	/** Drawn as a concept rather than a literal map of the system. */
	conceptual: boolean;
	knowledgeRefs: string[];
	nodes: VisualNode[];
	edges: VisualEdge[];
	groups: VisualGroup[];
	data: VisualDatum[];
	/** The cards it refers to that still exist, in reference order. */
	cards: VisualCard[];
}

// ---- shared rows -------------------------------------------------------------

export interface Label {
	id: string;
	title: string;
}

export interface SubjectBadge {
	id: string;
	title: string;
	description: string | null;
	colorKey: string;
	lastSourceDate: string | null;
}

export interface Place {
	subjectId: string;
	subjectTitle: string;
	colorKey: string;
	zoneId: string;
	zoneTitle: string;
}

export interface CardSummary {
	id: string;
	type: CardType;
	revision: number;
	title: string;
	summary: string;
	payload: CardPayload;
	epistemicStatus: EpistemicStatus;
	lifecycleStatus: LifecycleStatus;
	effectiveDate: string | null;
	evidenceCount: number;
	relationCount: number;
}

// ---- level 1: map ----------------------------------------------------------

export interface SubjectTile extends SubjectBadge {
	zones: Label[];
	zoneCount: number;
}

export interface SubjectLink {
	fromId: string;
	toId: string;
	kind: RelationKind;
	inferred: boolean;
	rationale: string | null;
}

export interface MapView {
	subjects: SubjectTile[];
	links: SubjectLink[];
}

// ---- level 2: subject ------------------------------------------------------

export interface ZonePreview {
	id: string;
	title: string;
	description: string | null;
	/** Stable per zone, from its layout slot. */
	colorKey: string;
	cardCount: number;
	openCount: number;
	previews: string[];
}

export interface RelatedSubject {
	id: string;
	title: string;
	colorKey: string;
	kind: RelationKind;
	inferred: boolean;
	rationale: string | null;
	outgoing: boolean;
}

export interface SubjectView {
	subject: SubjectBadge;
	/** Overviews that synthesize the subject's cards; the first leads. */
	visuals: VisualView[];
	zones: ZonePreview[];
	related: RelatedSubject[];
}

// ---- level 3: zone ---------------------------------------------------------

export interface ZoneHeader {
	id: string;
	title: string;
	description: string | null;
}

export interface ZoneCard extends CardSummary {
	isPrimary: boolean;
	/** The card's primary place, when this zone is a secondary one. */
	home: Place | null;
}

export interface ZoneView {
	subject: SubjectBadge;
	zone: ZoneHeader;
	siblings: Label[];
	visuals: VisualView[];
	cards: ZoneCard[];
}

// ---- level 4: card ---------------------------------------------------------

export interface EvidenceView {
	id: string;
	sourceId: string;
	sourceTitle: string | null;
	sourceDate: string;
	excerpt: string;
	locatorUrl: string | null;
	timestampLabel: string | null;
}

export interface RelatedCard {
	id: string;
	type: CardType;
	title: string;
	epistemicStatus: EpistemicStatus;
	kind: RelationKind;
	outgoing: boolean;
	inferred: boolean;
	rationale: string | null;
	/** The excerpts that state the link, when the source states it. */
	excerpts: string[];
	home: Place;
}

export interface CardDetail extends CardSummary {
	home: Place;
	alsoIn: Place[];
	/** The excerpts of the current revision; claims cite them by id. */
	evidence: EvidenceView[];
	related: RelatedCard[];
	visuals: VisualView[];
}

export interface VersionView {
	revision: number;
	title: string;
	summary: string;
	epistemicStatus: EpistemicStatus;
	lifecycleStatus: LifecycleStatus;
	effectiveDate: string | null;
	reason: string | null;
	createdAt: string;
	isCurrent: boolean;
	evidenceCount: number;
}

export interface SourceView {
	id: string;
	title: string | null;
	capturedAt: string;
	eventDate: string | null;
	sourceUrl: string | null;
	before: string;
	highlight: string;
	after: string;
}

export interface SearchHit {
	kind: SearchKind;
	id: string;
	title: string;
	snippet: string;
	subjectId: string;
	subjectTitle: string;
	colorKey: string;
	zoneId: string | null;
	zoneTitle: string | null;
}

// ---- capture ----------------------------------------------------------------

export interface CaptureInput {
	text: string;
	title?: string;
	eventDate?: string;
	sourceUrl?: string;
}

export interface ChangeSummary {
	subjectsCreated: number;
	zonesCreated: number;
	cardsCreated: number;
	cardsUpdated: number;
	evidenceAdded: number;
	linksAdded: number;
	/** Cards whose primary zone changed (reclassified). */
	cardsMoved: number;
	visualsCreated: number;
	visualsUpdated: number;
	subjectIds: string[];
}

/** How many knowledge units of the source went where. */
export interface CoverageCounts {
	created: number;
	integrated: number;
	alreadyKnown: number;
	ignored: number;
}

/** One knowledge unit the model found in the source and where it went. */
export interface CoverageEntry {
	knowledgeId: string;
	description: string;
	quote: string;
	disposition: CoverageDisposition;
	targetIds: string[];
	reason: string | null;
}

/** Something the model wants the user to check. */
export interface RunWarning {
	kind: WarningKind;
	message: string;
	entityIds: string[];
}

/** What one provider call consumed, as the provider reported it. */
export interface RunUsage {
	/** The model as configured. */
	model: string;
	inputTokens: number;
	/** Part of the input billed at the cheaper cached rate. */
	cachedInputTokens: number;
	/** Everything generated, reasoning included. */
	outputTokens: number;
	/** Part of the output spent reasoning, never shown. */
	reasoningTokens: number;
	/** US dollars at list price; null when the model's price is unknown. */
	estimatedCostUsd: number | null;
}

/**
 * One provider step of a run: sent as it starts and as it ends while the run
 * goes on (`running`, then `done`, `skipped` or `failed`), and kept with the
 * run once it ended.
 */
export interface StepReport {
	step: PipelineStep;
	status: StepStatus;
	/** What the step produced: units found, cards written, visuals drawn. */
	count: number | null;
	/** What the call consumed; null when nothing was billed or reported. */
	usage: RunUsage | null;
	error: string | null;
}

export interface RunView {
	id: string;
	sourceId: string;
	status: RunStatus;
	summary: ChangeSummary;
	coverage: CoverageCounts;
	/** The units the model left out on purpose, with its reasons. */
	ignored: CoverageEntry[];
	/** What the model was unsure of: worth a look. */
	warnings: RunWarning[];
	error: string | null;
	createdAt: string;
	completedAt: string | null;
	/** Each provider step that ended, in order, with what it consumed (no
	 *  usage for the sample map). The run's cost is their sum. */
	steps: StepReport[];
}

export interface CaptureOutcome {
	sourceId: string;
	duplicate: boolean;
	run: RunView | null;
}

// ---- settings ---------------------------------------------------------------

export type ProviderKind = 'none' | 'openai';

/** The model each step of a run uses. */
export interface StepModels {
	extraction: string;
	integration: string;
	visuals: string;
}

/** The extraction provider chosen in Settings. Never carries the key itself. */
export interface ProviderView {
	kind: ProviderKind;
	models: StepModels;
	suggestedModels: string[];
	hasKey: boolean;
	/** "ending in WXYZ", so the user can recognize the saved key. */
	keyHint: string | null;
}

export interface ProviderInput {
	kind: ProviderKind;
	models: StepModels;
	/** A new key to save. Leave it out to keep the saved one. */
	apiKey?: string;
}

// ---- navigation -------------------------------------------------------------

export interface Location {
	subjectId?: string | null;
	zoneId?: string | null;
	cardId?: string | null;
}
