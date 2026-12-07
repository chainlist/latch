/**
 * The words the interface uses for the domain vocabulary. Views never spell
 * out an enum value themselves.
 */

import type {
	ActionStatus,
	CardType,
	CoverageDisposition,
	EpistemicStatus,
	LifecycleStatus,
	PipelineStep,
	ProviderKind,
	RelationKind,
	StepStatus,
	VisualState,
	VisualType,
	WarningKind
} from '#lib/api/types.ts';

export const CARD_TYPES: Record<CardType, { label: string; group: string }> = {
	mechanism: { label: 'Mechanism', group: 'How it works' },
	decision: { label: 'Decision', group: 'Decisions' },
	fact: { label: 'Fact', group: 'Facts' },
	question: { label: 'Question', group: 'Open questions' },
	risk: { label: 'Risk', group: 'Risks' },
	action: { label: 'Action', group: 'Next steps' },
	reference: { label: 'Reference', group: 'References' }
};

/** Order of card groups in a zone: how it works, then what was decided. */
export const CARD_TYPE_ORDER: CardType[] = [
	'mechanism',
	'decision',
	'fact',
	'question',
	'risk',
	'action',
	'reference'
];

export const EPISTEMIC_STATUSES: Record<EpistemicStatus, { label: string; hint: string }> = {
	reported: { label: 'Reported', hint: 'Stated in a source' },
	agreed: { label: 'Agreed', hint: 'Explicitly agreed' },
	proposed: { label: 'Proposed', hint: 'Suggested, not decided' },
	unresolved: { label: 'Unresolved', hint: 'Open, no answer yet' },
	disputed: { label: 'Disputed', hint: 'Sources disagree' }
};

export const LIFECYCLE_STATUSES: Record<LifecycleStatus, string> = {
	active: 'Current',
	superseded: 'Superseded',
	archived: 'Archived'
};

export const ACTION_STATUSES: Record<ActionStatus, string> = {
	unknown: 'Status unknown',
	open: 'Open',
	done: 'Done',
	cancelled: 'Cancelled'
};

/** A relation read from either end: "A depends on B", "B is needed by A". */
export const RELATION_KINDS: Record<RelationKind, { outgoing: string; incoming: string }> = {
	related_to: { outgoing: 'Related to', incoming: 'Related to' },
	depends_on: { outgoing: 'Depends on', incoming: 'Needed by' },
	explains: { outgoing: 'Explains', incoming: 'Explained by' },
	contradicts: { outgoing: 'Contradicts', incoming: 'Contradicted by' },
	supersedes: { outgoing: 'Replaces', incoming: 'Replaced by' },
	part_of: { outgoing: 'Part of', incoming: 'Includes' },
	mitigates: { outgoing: 'Mitigates', incoming: 'Mitigated by' }
};

export function relationLabel(kind: RelationKind, outgoing: boolean): string {
	const words = RELATION_KINDS[kind];
	return outgoing ? words.outgoing : words.incoming;
}

export const VISUAL_TYPES: Record<VisualType, string> = {
	architecture: 'Architecture',
	flow: 'Flow',
	hierarchy: 'Hierarchy',
	state_machine: 'States',
	comparison: 'Comparison',
	timeline: 'Timeline',
	metric: 'Figures'
};

/** Which state of the world a visual shows; the current state needs no badge. */
export const VISUAL_STATES: Record<VisualState, string | null> = {
	current: null,
	unspecified: null,
	target: 'Target state',
	planned: 'Planned',
	historical: 'Historical'
};

/** What became of the knowledge found in a source, counted per run. */
export const COVERAGE_DISPOSITIONS: Record<CoverageDisposition, string> = {
	created: 'new',
	integrated: 'added to existing cards',
	already_known: 'already known',
	ignored: 'left out'
};

export const WARNING_KINDS: Record<WarningKind, string> = {
	potential_duplicate: 'Possible duplicate',
	insufficient_context: 'Missing context',
	conflict: 'Conflict',
	ambiguity: 'Ambiguous'
};

/** Extraction providers, and what choosing each one means for the user's text. */
export const PROVIDERS: Record<ProviderKind, { label: string; description: string }> = {
	none: {
		label: 'None',
		description:
			'Captures stay on this computer. They are saved, and organized once a provider is set up.'
	},
	openai: {
		label: 'OpenAI',
		description:
			'Each capture is sent to OpenAI in up to three steps: its full text, to find the knowledge in it; what was found, with the titles of your subjects and zones and the cards it clearly restates, to file it; then the zones it changed, to update their visuals. Requests are sent with storage turned off. Each result shows the tokens used and the estimated cost of each step.'
	}
};

/**
 * The steps of a run, as the capture dialog shows them (`title`, followed by
 * an ellipsis while the step runs), what each produced, why it was skipped,
 * and the Settings field for its model.
 */
export const PIPELINE_STEPS: Record<
	PipelineStep,
	{ title: string; unit: [string, string]; skipped: string; model: string }
> = {
	extraction: {
		title: 'Extracting knowledge',
		unit: ['unit found', 'units found'],
		skipped: 'Nothing to extract',
		model: 'Extraction'
	},
	integration: {
		title: 'Integrating into the map and resolving conflicts',
		unit: ['card written', 'cards written'],
		skipped: 'Nothing to integrate',
		model: 'Integration'
	},
	visuals: {
		title: 'Updating visuals',
		unit: ['visual drawn', 'visuals drawn'],
		skipped: 'no zone changed',
		model: 'Visuals'
	}
};

export const PIPELINE_STEP_ORDER: PipelineStep[] = ['extraction', 'integration', 'visuals'];

export const STEP_STATUSES: Record<StepStatus, string> = {
	running: 'In progress',
	done: 'Done',
	skipped: 'Skipped',
	failed: 'Failed'
};
