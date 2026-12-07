import type { LucideIcon } from '@lucide/svelte';
import CircleArrowRight from '@lucide/svelte/icons/circle-arrow-right';
import CircleCheck from '@lucide/svelte/icons/circle-check';
import CircleQuestionMark from '@lucide/svelte/icons/circle-question-mark';
import Info from '@lucide/svelte/icons/info';
import Link from '@lucide/svelte/icons/link';
import TriangleExclamationPoint from '@lucide/svelte/icons/triangle-exclamation-point';
import Workflow from '@lucide/svelte/icons/workflow';

import type { CardType } from '#lib/api/types.ts';

/** One icon per card type, used wherever a card's type is shown. */
export const TYPE_ICONS: Record<CardType, LucideIcon> = {
	mechanism: Workflow,
	decision: CircleCheck,
	fact: Info,
	question: CircleQuestionMark,
	risk: TriangleExclamationPoint,
	action: CircleArrowRight,
	reference: Link
};
