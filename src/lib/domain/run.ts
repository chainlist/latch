/**
 * A run as its steps report it: the steps seen so far while it goes on, and
 * what they consumed together once it is over.
 */

import type { PipelineStep, RunUsage, StepModels, StepReport } from '#lib/api/types.ts';

import { PIPELINE_STEP_ORDER } from './labels.ts';

/** The steps so far, with `report` replacing the earlier report of its step. */
export function withStep(steps: StepReport[], report: StepReport): StepReport[] {
	const others = steps.filter((step) => step.step !== report.step);
	return [...others, report].sort((a, b) => order(a.step) - order(b.step));
}

function order(step: PipelineStep): number {
	return PIPELINE_STEP_ORDER.indexOf(step);
}

/**
 * What the steps consumed together, or null when none reported anything.
 * The cost is known only when every billed step's is; otherwise `model`
 * names the models without a known price.
 */
export function totalUsage(steps: StepReport[]): RunUsage | null {
	const billed = steps.flatMap((step) => (step.usage ? [step.usage] : []));
	if (!billed.length) return null;
	const unpriced = billed.filter((usage) => usage.estimatedCostUsd === null);
	const sum = (pick: (usage: RunUsage) => number) =>
		billed.reduce((total, usage) => total + pick(usage), 0);
	return {
		model: distinct((unpriced.length ? unpriced : billed).map((usage) => usage.model)).join(', '),
		inputTokens: sum((usage) => usage.inputTokens),
		cachedInputTokens: sum((usage) => usage.cachedInputTokens),
		outputTokens: sum((usage) => usage.outputTokens),
		reasoningTokens: sum((usage) => usage.reasoningTokens),
		estimatedCostUsd: unpriced.length ? null : sum((usage) => usage.estimatedCostUsd ?? 0)
	};
}

/** Each model the steps use, once, in step order. */
export function distinctModels(models: StepModels): string[] {
	return distinct(PIPELINE_STEP_ORDER.map((step) => models[step].trim()).filter(Boolean));
}

function distinct(values: string[]): string[] {
	return [...new Set(values)];
}
