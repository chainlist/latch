import type { MapView, RelatedSubject } from '#lib/api/types.ts';

/** The subjects linked to one subject of the map, from either end of the link. */
export function relatedSubjects(map: MapView, subjectId: string): RelatedSubject[] {
	const related: RelatedSubject[] = [];
	for (const link of map.links) {
		const outgoing = link.fromId === subjectId;
		if (!outgoing && link.toId !== subjectId) continue;
		const other = map.subjects.find((s) => s.id === (outgoing ? link.toId : link.fromId));
		if (!other) continue;
		related.push({
			id: other.id,
			title: other.title,
			colorKey: other.colorKey,
			kind: link.kind,
			inferred: link.inferred,
			rationale: link.rationale,
			outgoing
		});
	}
	return related;
}
