import { redirect } from '@sveltejs/kit';

import { getCard } from '#lib/api/commands.ts';
import { loaded } from '#lib/api/load.ts';
import { placeHref } from '#lib/navigation/routes.ts';

import type { PageLoad } from './$types';

/** A card's canonical detail: its primary zone with the card focused. */
export const load: PageLoad = async ({ params }) => {
	const card = await loaded(getCard(params.cardId));
	redirect(307, placeHref(card.home, card.id));
};
