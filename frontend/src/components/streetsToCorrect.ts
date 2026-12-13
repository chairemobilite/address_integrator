import { CORRECTION_STEPS, type StreetDifference } from './combinedStreetModels.js';

/** Order of two streets to correct: by step, then from south to north by their south end */
const compareStreets = (a: StreetDifference, b: StreetDifference): number =>
    CORRECTION_STEPS.indexOf(a.step ?? 'other') - CORRECTION_STEPS.indexOf(b.step ?? 'other') ||
    a.bounds[1] - b.bounds[1];

/**
 * Streets in the order they are corrected: the streets to split first, then those missing an `official_name` in
 * OSM, then the others (see `CORRECTION_STEPS`); from south to north in each step, those at the same latitude
 * staying in the order of the list
 * @param streets RQRR road segments and OSM streets with their extent
 * @returns The streets in this order, in a new list
 */
export const inCorrectionOrder = (streets: StreetDifference[]): StreetDifference[] =>
    [...streets].sort(compareStreets);

/**
 * Street to correct after the selected one, back to the first one after the last one. When the selected one is
 * not to correct, e.g. the last stop once its difference is decided, the first one from the step and the
 * latitude of the last stop, to carry on from there; the first one of the list without last stop.
 * @param streets Streets to correct, in their order (see `inCorrectionOrder`)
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
        ? streets.find((street) => compareStreets(street, lastStop) >= 0)
        : undefined;
    return fromLastStop ?? streets[0];
};
