import React from 'react';

import { request } from '../socket.js';
import type { StreetDifference } from './combinedStreetModels.js';

/** Ids of the RQRR road segments and of the OSM streets differing from the other source */
export type OsmMismatches = {
    rqrrIds: number[];
    osmIds: number[];
    /** RQRR road segments differing from OSM themselves, without those only of a street not combined or
     * combined with an error */
    differingRqrrIds: number[];
    /** OSM streets differing from the RQRR themselves */
    differingOsmIds: number[];
    /** RQRR road segments not differing, whose street is combined and not ignored */
    combinedRqrrIds: number[];
    /** OSM streets not differing, whose street is combined and not ignored */
    combinedOsmIds: number[];
    /** What to correct: each differing road segment or OSM street, and each street with a combination error */
    toCorrect: StreetDifference[];
    /** Keys of the street names with a difference between RQRR and OSM, sorted, by municipality code */
    differingKeys: Record<number, string[]>;
};

/**
 * RQRR road segments and OSM streets of the municipalities differing from the other source (see
 * `get_osm_mismatches`), and those of a combined street, undefined without municipality or while those of
 * newly selected municipalities load
 * @param municipalityCodes Codes of the selected municipalities
 * @param version Changed after each OSM streets download, to compare them again
 * @param onError Called with the error message when the request fails
 * @returns The differing ids and the combined ones
 */
export const useOsmMismatches = (
    municipalityCodes: number[],
    version: number,
    onError: (message: string) => void
): OsmMismatches | undefined => {
    const [mismatches, setMismatches] = React.useState<OsmMismatches>();
    // Stable dependency: the array itself is new at each render of the parent
    const codesKey = municipalityCodes.join(',');

    // Those of other municipalities are dropped at once; after a download or a decision, those of the same
    // ones are kept until compared again: the map and the next street to correct go on meanwhile
    React.useEffect(() => setMismatches(undefined), [codesKey]);
    React.useEffect(() => {
        if (municipalityCodes.length === 0) {
            return;
        }
        // Ignore responses of selections replaced by a newer one
        let current = true;
        request<OsmMismatches>('rqrr.osmMismatches', municipalityCodes)
            .then((found) => current && setMismatches(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [codesKey, version, onError]);

    return mismatches;
};
