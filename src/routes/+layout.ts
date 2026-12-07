import { redirect } from '@sveltejs/kit';

import { restoreLocation } from '#lib/api/commands.ts';
import { locationHref, mapHref } from '#lib/navigation/routes.ts';

import type { LayoutLoad } from './$types';

// A client-rendered app: Tauri serves the static build, there is no server.
export const ssr = false;

let restored = false;

/**
 * On launch, reopen the last valid place (spec 3.2). Only once: Home and
 * every later visit to the map stay on the map.
 */
export const load: LayoutLoad = async ({ url }) => {
	if (restored) return;
	restored = true;
	if (url.pathname !== mapHref()) return;
	const location = await restoreLocation().catch(() => null);
	if (location?.subjectId) redirect(307, locationHref(location));
};
