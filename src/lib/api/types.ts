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
	'related_to' | 'depends_on' | 'explains' | 'contradicts' | 'supersedes' | 'part_of';
export type RunStatus = 'queued' | 'processing' | 'completed' | 'failed' | 'undone';
export type DiagramKind = 'flow' | 'hierarchy' | 'comparison' | 'timeline' | 'metric' | 'none';
export type Tone = 'neutral' | 'accent' | 'positive' | 'warning' | 'muted';
export type SearchKind = 'subject' | 'zone' | 'card';

// ---- payload ---------------------------------------------------------------

export interface DiagramNode {
	id: string;
	label: string;
	cardRef?: string;
	tone?: Tone;
	inferred?: boolean;
}

export interface DiagramEdge {
	from: string;
	to: string;
	label?: string;
	inferred?: boolean;
}

export interface DiagramRow {
	label: string;
	values: string[];
}

export interface DiagramMetric {
	label: string;
	value: number;
	max?: number;
	unit?: string;
}

export interface DiagramEvent {
	label: string;
	date?: string;
	detail?: string;
}

export interface Diagram {
	kind: DiagramKind;
	title?: string;
	nodes?: DiagramNode[];
	edges?: DiagramEdge[];
	columns?: string[];
	rows?: DiagramRow[];
	metrics?: DiagramMetric[];
	events?: DiagramEvent[];
}

export interface Alternative {
	key: string;
	label: string;
	detail?: string;
}

export interface CardPayload {
	rationale?: string;
	value?: string;
	unit?: string;
	scope?: string;
	owner?: string;
	dueDate?: string;
	actionStatus?: ActionStatus;
	impact?: string;
	mitigation?: string;
	url?: string;
	alternatives?: Alternative[];
	diagram?: Diagram;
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

export interface Overview {
	cardId: string;
	zoneId: string;
	title: string;
	summary: string;
	epistemicStatus: EpistemicStatus;
	diagram: Diagram;
}

export interface ZonePreview {
	id: string;
	title: string;
	description: string | null;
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
	overview: Overview | null;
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
	supports: string | null;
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
	home: Place;
}

export interface CardDetail extends CardSummary {
	home: Place;
	alsoIn: Place[];
	evidence: EvidenceView[];
	related: RelatedCard[];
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
	subjectIds: string[];
}

export interface RunView {
	id: string;
	sourceId: string;
	status: RunStatus;
	summary: ChangeSummary;
	error: string | null;
	createdAt: string;
	completedAt: string | null;
}

export interface CaptureOutcome {
	sourceId: string;
	duplicate: boolean;
	run: RunView | null;
}

// ---- navigation -------------------------------------------------------------

export interface Location {
	subjectId?: string | null;
	zoneId?: string | null;
	cardId?: string | null;
}
