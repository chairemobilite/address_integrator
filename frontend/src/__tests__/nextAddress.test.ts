import { describe, expect, test } from 'vitest';
import type { Feature, Point } from 'geojson';

import { nextAddress } from '../components/nextAddress.js';

/** Address of the unit 1 not combined with this civic number */
const address = (numero: number): Feature<Point> => ({
    type: 'Feature',
    properties: { id_provinc: '1', numero, etiquette: String(numero), combinee: false },
    geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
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
