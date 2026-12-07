// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
	namespace App {
		interface Error {
			message: string;
			/** Backend error kind, when the failure came from a command. */
			kind?: string;
		}
	}
}

export {};
