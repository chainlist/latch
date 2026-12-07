/**
 * The words the interface uses for the domain vocabulary. Views never spell
 * out an enum value themselves.
 */

import type {
	ActionStatus,
	CardType,
	EpistemicStatus,
	LifecycleStatus,
	RelationKind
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
	part_of: { outgoing: 'Part of', incoming: 'Includes' }
};

export function relationLabel(kind: RelationKind, outgoing: boolean): string {
	const words = RELATION_KINDS[kind];
	return outgoing ? words.outgoing : words.incoming;
}
