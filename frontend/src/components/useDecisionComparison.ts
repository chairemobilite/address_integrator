import React from 'react';

import { request } from '../socket.js';

type DecisionComparison = {
    /** Codes of the selected municipalities */
    municipalityCodes: number[];
    /** Whether the streets of the municipalities are combined again when their differing keys change (see
     * `CombinedStreets`), which ends by `onCompared` */
    isCombining: boolean;
    /** Keys of the street names differing between RQRR and OSM at the last comparison, by municipality code */
    differingKeys: Record<number, string[]> | undefined;
    /** Called with the keys differing after the decision */
    onDifferingKeys: (keys: Record<number, string[]>) => void;
    /** Called when the map is to compute the streets again: no combination follows the decision */
    onCompared: () => void;
    onError: (message: string) => void;
};

/**
 * Callback to call after a RQRR / OSM difference is ignored or reported, or no longer. The streets of the map
 * are computed once after a decision: at once when no combination follows, otherwise after the combination,
 * which changes the streets with an error. Whether one follows is told by the differing keys
 * (`rqrr.differingKeys`), read much faster than the streets of the map.
 * @returns The callback, the same at each render
 */
export const useDecisionComparison = (comparison: DecisionComparison): (() => void) => {
    // Read when the callback is called, long after the render that created it
    const latest = React.useRef(comparison);
    latest.current = comparison;

    return React.useCallback(() => {
        const { municipalityCodes, isCombining, onCompared, onError } = latest.current;
        if (!isCombining || municipalityCodes.length === 0) {
            onCompared();
            return;
        }
        request<Record<number, string[]>>('rqrr.differingKeys', municipalityCodes)
            .then((found) => {
                const { differingKeys, onDifferingKeys } = latest.current;
                const isUnchanged = municipalityCodes.every(
                    (code) => found[code]?.join('\n') === differingKeys?.[code]?.join('\n')
                );
                onDifferingKeys(found);
                if (isUnchanged) {
                    onCompared();
                }
            })
            .catch((e: Error) => {
                onError(e.message);
                onCompared();
            });
    }, []);
};
