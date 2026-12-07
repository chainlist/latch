import { error } from '@sveltejs/kit';

import { BackendError } from './client.ts';

/**
 * Awaits a command inside a route `load`, turning a backend failure into
 * the route's error page (404 for missing entities).
 */
export async function loaded<T>(request: Promise<T>): Promise<T> {
	try {
		return await request;
	} catch (cause) {
		const failure = BackendError.from(cause);
		const status = failure.kind === 'not_found' ? 404 : 500;
		error(status, { message: failure.message, kind: failure.kind });
	}
}
