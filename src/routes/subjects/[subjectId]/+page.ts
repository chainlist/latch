import { getSubject } from '#lib/api/commands.ts';
import { loaded } from '#lib/api/load.ts';

import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => ({
	view: await loaded(getSubject(params.subjectId))
});
