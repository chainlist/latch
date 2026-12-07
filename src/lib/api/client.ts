import { Channel, invoke, isTauri, type InvokeArgs } from '@tauri-apps/api/core';

/** A failed command, as the backend reports it: `{ kind, message }`. */
export class BackendError extends Error {
	readonly kind: string;

	constructor(kind: string, message: string) {
		super(message);
		this.name = 'BackendError';
		this.kind = kind;
	}

	static from(cause: unknown): BackendError {
		if (cause instanceof BackendError) return cause;
		if (isReported(cause)) return new BackendError(cause.kind, cause.message);
		const message = cause instanceof Error ? cause.message : String(cause);
		return new BackendError('internal', message);
	}
}

function isReported(value: unknown): value is { kind: string; message: string } {
	return (
		typeof value === 'object' &&
		value !== null &&
		typeof (value as { kind?: unknown }).kind === 'string' &&
		typeof (value as { message?: unknown }).message === 'string'
	);
}

/**
 * A channel a command reports progress on, passed as one of its arguments.
 * Outside the desktop app there is none (the call itself then fails).
 */
export function progress<T>(onmessage: (message: T) => void): Channel<T> | null {
	return isTauri() ? new Channel<T>(onmessage) : null;
}

/**
 * Calls a backend command. Every failure becomes a {@link BackendError}, so
 * callers handle one error type.
 */
export async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
	if (!isTauri()) {
		throw new BackendError('unavailable', 'Vestige runs inside its desktop app.');
	}
	try {
		return await invoke<T>(command, args);
	} catch (cause) {
		throw BackendError.from(cause);
	}
}
