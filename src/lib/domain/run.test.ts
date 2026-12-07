import { describe, expect, it } from 'vitest';

import type { RunUsage, StepReport } from '#lib/api/types.ts';

import { distinctModels, totalUsage, withStep } from './run.ts';

const usage = (model: string, cost: number | null): RunUsage => ({
	model,
	inputTokens: 1000,
	cachedInputTokens: 200,
	outputTokens: 500,
	reasoningTokens: 100,
	estimatedCostUsd: cost
});

const report = (
	step: StepReport['step'],
	status: StepReport['status'],
	extra: Partial<StepReport> = {}
): StepReport => ({
	step,
	status,
	count: null,
	usage: null,
	error: null,
	...extra
});

describe('run', () => {
	it('keeps one report per step, in step order', () => {
		let steps: StepReport[] = [];
		steps = withStep(steps, report('extraction', 'running'));
		steps = withStep(steps, report('extraction', 'done', { count: 4 }));
		steps = withStep(steps, report('visuals', 'skipped'));
		steps = withStep(steps, report('integration', 'done'));
		expect(steps.map((s) => `${s.step}:${s.status}`)).toEqual([
			'extraction:done',
			'integration:done',
			'visuals:skipped'
		]);
		expect(steps[0]?.count).toBe(4);
	});

	it('adds up what the steps consumed', () => {
		const steps = [
			report('extraction', 'done', { usage: usage('gpt-6-luna', 0.001) }),
			report('integration', 'done', { usage: usage('gpt-6.1-terra', 0.02) }),
			report('visuals', 'skipped')
		];
		const total = totalUsage(steps);
		expect(total).toMatchObject({
			model: 'gpt-6-luna, gpt-6.1-terra',
			inputTokens: 2000,
			cachedInputTokens: 400,
			outputTokens: 1000,
			reasoningTokens: 200
		});
		expect(total?.estimatedCostUsd).toBeCloseTo(0.021);
	});

	it('knows the total cost only when every step has a price', () => {
		const steps = [
			report('extraction', 'done', { usage: usage('gpt-6-luna', 0.001) }),
			report('integration', 'failed', { usage: usage('custom-model', null) })
		];
		const total = totalUsage(steps);
		expect(total?.estimatedCostUsd).toBeNull();
		expect(total?.model).toBe('custom-model');
		expect(totalUsage([report('extraction', 'failed')])).toBeNull();
	});

	it('lists each model once, in step order', () => {
		const models = {
			extraction: 'gpt-6-luna',
			integration: 'gpt-6.1-terra',
			visuals: ' gpt-6-luna '
		};
		expect(distinctModels(models)).toEqual(['gpt-6-luna', 'gpt-6.1-terra']);
	});
});
