import { redirect } from '@sveltejs/kit';

import { getZone } from '#lib/api/commands.ts';
import { loaded } from '#lib/api/load.ts';
import { zoneHref } from '#lib/navigation/routes.ts';

import type { PageLoad } from './$types';

// Only the route params are read here, so focusing a card (?card=) opens
// the panel without loading the zone again.
export const load: PageLoad = async ({ params }) => {
	const view = await loaded(getZone(params.zoneId));
	if (view.subject.id !== params.subjectId) redirect(308, zoneHref(view.subject.id, view.zone.id));
	return { view };
};
