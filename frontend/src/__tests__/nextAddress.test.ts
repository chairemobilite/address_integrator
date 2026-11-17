import { describe, expect, test } from 'vitest';
import type { Feature, Point } from 'geojson';

import { nextAddress, southToNorth } from '../components/nextAddress.js';

/** Address of the unit 1 not combined with this civic number, at this latitude */
const address = (numero: number, latitude = 47.6): Feature<Point> => ({
    type: 'Feature',
    properties: { id_provinc: '1', numero, etiquette: String(numero), combinee: false },
    geometry: { type: 'Point', coordinates: [-61.5, latitude] },
});

const list = [address(7), address(9), address(11)];

describe('nextAddress', () => {
    test.each([
        ['the first one when none is open', list, undefined, 7],
        ['the one after the open one', list, address(7).properties, 9],
        ['back to the first one after the last', list, address(11).properties, 7],
        ['the first one when the open one is not in the list', list, address(13).properties, 7],
        ['none in an empty list', [], address(7).properties, undefined],
        ['the one after the done one', list, address(7).properties, 11, [9]],
        ['the first one not done after the last', list, address(11).properties, 9, [7]],
        ['none when all are done', list, address(7).properties, undefined, [7, 9, 11]],
    ])('%s', (_, addresses, open, expected, done: number[] = []) => {
        const isDone = (feature: Feature<Point>) => done.includes(feature.properties?.numero);
        expect(nextAddress(addresses, open ?? undefined, isDone)?.properties?.numero).toEqual(
            expected
        );
    });
});

describe('southToNorth', () => {
    test.each([
        { description: 'no address', addresses: [], expected: [] },
        {
            description: 'by latitude, whatever the order of the list',
            addresses: [address(7, 47.6), address(9, 47.4), address(11, 47.5)],
            expected: [9, 11, 7],
        },
        {
            description: 'in the order of the list at the same latitude',
            addresses: [address(11, 47.5), address(7, 47.5), address(9, 47.4)],
            expected: [9, 11, 7],
        },
    ])('$description', ({ addresses, expected }) => {
        expect(southToNorth(addresses).map((feature) => feature.properties?.numero)).toEqual(
            expected
        );
    });
});
