import type { StreetDifference } from './combinedStreetModels.js';

/**
 * Streets from south to north by their south end, those at the same latitude staying in the order of the list
 * @param streets RQRR road segments and OSM streets with their extent
 * @returns The streets by latitude, in a new list
 */
export const southToNorth = (streets: StreetDifference[]): StreetDifference[] =>
    [...streets].sort((a, b) => a.bounds[1] - b.bounds[1]);

/**
 * Next street to correct after the selected one, the first one when none is selected or the selected one is not
 * in the list, and back to the first one after the last
 * @param streets Streets to correct, in the order to follow
 * @param selected Selected RQRR road segment or OSM street, if any
 * @returns The next street, none when the list is empty
 */
export const nextStreetToCorrect = (
    streets: StreetDifference[],
    selected: Pick<StreetDifference, 'source' | 'id'> | undefined
): StreetDifference | undefined => {
    const index = selected
        ? streets.findIndex(
              (street) => street.source === selected.source && street.id === selected.id
          )
        : -1;
    return streets[(index + 1) % streets.length];
};
