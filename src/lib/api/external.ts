import { openUrl } from '@tauri-apps/plugin-opener';

/** Links stay inert in the page: only a user action opens one, in the browser. */
export function isWebLink(value: string): boolean {
	try {
		const url = new URL(value);
		return url.protocol === 'https:' || url.protocol === 'http:';
	} catch {
		return false;
	}
}

export function hostOf(value: string): string {
	try {
		return new URL(value).host;
	} catch {
		return value;
	}
}

export async function openExternal(value: string): Promise<void> {
	if (isWebLink(value)) await openUrl(value);
}
