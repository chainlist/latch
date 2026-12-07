import { getMap } from '#lib/api/commands.ts';
import { loaded } from '#lib/api/load.ts';

import type { PageLoad } from './$types';

export const load: PageLoad = async () => ({ map: await loaded(getMap()) });
