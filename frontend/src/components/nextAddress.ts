import type { Feature, Point } from 'geojson';

import { isSameAddress } from './samePointAddresses.js';

/**
 * Next address of a list after the open one, the first one when none is open or it is not in the list, and back to
 * the first one after the last, skipping the addresses done
 * @param addresses Addresses of the list, in its order
 * @param open Properties of the open address, if any
 * @param isDone Whether an address of the list is done since the list was made (e.g. it has a decision)
 * @returns The next address, none when the list is empty or all its addresses are done
 */
export const nextAddress = (
    addresses: Feature<Point>[],
    open: Record<string, unknown> | undefined,
    isDone: (address: Feature<Point>) => boolean = () => false
): Feature<Point> | undefined => {
    const index = open ? addresses.findIndex((feature) => isSameAddress(feature, open)) : -1;
    return Array.from(
        addresses,
        (_, step) => addresses[(index + 1 + step) % addresses.length]
    ).find((address) => !isDone(address));
};

/**
 * Addresses from south to north, those at the same latitude staying in the order of the list
 * @param addresses Addresses of a list, in its order
 * @returns The addresses by latitude, in a new list
 */
export const southToNorth = (addresses: Feature<Point>[]): Feature<Point>[] =>
    [...addresses].sort((a, b) => a.geometry.coordinates[1] - b.geometry.coordinates[1]);
