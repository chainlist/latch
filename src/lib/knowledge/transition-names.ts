/**
 * View transition names shared by a tile and the page it zooms into, so
 * the tile grows into the page header (semantic zoom, spec 5.5). Each name
 * must be unique on a page: one per subject and one per zone.
 */

export const subjectTransition = (subjectId: string) => `subject-${subjectId}`;
export const zoneTransition = (zoneId: string) => `zone-${zoneId}`;
