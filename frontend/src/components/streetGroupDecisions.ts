import { request } from '../socket.js';

/** A RQRR road segment or an OSM street of the map */
export type GroupStreet = { source: 'rqrr' | 'osm'; id: number };

/**
 * Give the decisions saved on the selected street (its ignored difference and its report, see
 * `StreetDifferenceActions`) to other streets of its source, or remove them from these streets: the streets
 * grouped with the selected one get the action of the group, a street removed from the group loses it.
 * Nothing changes when the selected street has no saved decision.
 * @param selected Selected street, whose decisions are those of its group
 * @param ids Ids of the streets of the same source getting or losing the decisions
 * @param remove Whether the decisions are removed from the streets
 * @returns Whether a decision of the streets changed
 */
export const applyGroupDecisions = async (
    selected: GroupStreet,
    ids: number[],
    remove: boolean
): Promise<boolean> => {
    const { source } = selected;
    const [ignored, report] = await Promise.all([
        request<boolean>('rqrr.ignoredDifference', selected),
        request<{ kind: string; note: string | null } | null>('rqrr.report', selected),
    ]);
    await Promise.all(
        ids.flatMap((id) => [
            ...(ignored
                ? [request<null>('rqrr.setDifferenceIgnored', { source, id, ignored: !remove })]
                : []),
            ...(report
                ? [request<null>('rqrr.setReport', { source, id, report: remove ? null : report })]
                : []),
        ])
    );
    return ids.length > 0 && (ignored || report !== null);
};
