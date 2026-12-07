import { BackendError } from './client.ts';

export interface Resource<T> {
	readonly data: T | undefined;
	readonly error: BackendError | undefined;
	readonly loading: boolean;
}

/**
 * Data a component fetches on demand (a card panel, a source excerpt,
 * search results), keyed by a reactive value.
 *
 * It holds only the answer for the current key: a new key drops the
 * previous data, answers for an outdated key are ignored, and everything
 * is released with the component. A `null` or `undefined` key fetches
 * nothing.
 */
export function resource<K, T>(
	key: () => K | null | undefined,
	fetch: (key: K) => Promise<T>
): Resource<T> {
	let data = $state.raw<T>();
	let error = $state.raw<BackendError>();
	let loading = $state(false);

	$effect(() => {
		const current = key();
		data = undefined;
		error = undefined;
		if (current === null || current === undefined) {
			loading = false;
			return;
		}
		let stale = false;
		loading = true;
		fetch(current).then(
			(value) => {
				if (stale) return;
				data = value;
				loading = false;
			},
			(cause: unknown) => {
				if (stale) return;
				error = BackendError.from(cause);
				loading = false;
			}
		);
		return () => {
			stale = true;
		};
	});

	return {
		get data() {
			return data;
		},
		get error() {
			return error;
		},
		get loading() {
			return loading;
		}
	};
}
