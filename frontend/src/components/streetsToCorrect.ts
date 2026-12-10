import type { StreetDifference } from './combinedStreetModels.js';

/**
 * Streets from south to north by their south end, those at the same latitude staying in the order of the list
 * @param streets RQRR road segments and OSM streets with their extent
 * @returns The streets by latitude, in a new list
 */
export const southToNorth = (streets: StreetDifference[]): StreetDifference[] =>
    [...streets].sort((a, b) => a.bounds[1] - b.bounds[1]);

/**
 * Street to correct after the selected one, back to the first one after the last one. When the selected one is
 * not to correct, e.g. the last stop once its difference is decided, the first one from the latitude of the
 * last stop, to carry on from there; the first one of the list without last stop.
 * @param streets Streets to correct, from south to north (see `southToNorth`)
 * @param selected Selected RQRR road segment or OSM street, if any
 * @param lastStop Last street this gave, if any
 * @returns The next street, none when the list is empty
 */
export const nextStreetToCorrect = (
    streets: StreetDifference[],
    selected: Pick<StreetDifference, 'source' | 'id'> | undefined,
    lastStop?: StreetDifference
): StreetDifference | undefined => {
    const index = selected
        ? streets.findIndex(
              (street) => street.source === selected.source && street.id === selected.id
          )
        : -1;
    if (index >= 0) {
        return streets[(index + 1) % streets.length];
    }
    const fromLastStop = lastStop
        ? streets.find((street) => street.bounds[1] >= lastStop.bounds[1])
        : undefined;
    return fromLastStop ?? streets[0];
};
