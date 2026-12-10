import { describe, expect, test } from 'vitest';

import type { StreetDifference } from '../components/combinedStreetModels.js';
import { nextStreetToCorrect, southToNorth } from '../components/streetsToCorrect.js';

const street = (source: 'rqrr' | 'osm', id: number, south: number): StreetDifference => ({
    source,
    id,
    bounds: [-73.6, south, -73.5, south + 0.01],
});

const SOUTH = street('osm', 3, 45.1);
const MIDDLE = street('rqrr', 3, 45.2);
const NORTH = street('rqrr', 7, 45.3);
/** As sent by the server: differences then streets with an error, in no order */
const STREETS = [NORTH, SOUTH, MIDDLE];

describe('southToNorth', () => {
    test('sorts the streets by their south end, in a new list', () => {
        expect(southToNorth(STREETS)).toEqual([SOUTH, MIDDLE, NORTH]);
        expect(STREETS).toEqual([NORTH, SOUTH, MIDDLE]);
    });
});

describe('nextStreetToCorrect', () => {
    const sorted = southToNorth(STREETS);

    test.each([
        { description: 'none selected: the first one', selected: undefined, expected: SOUTH },
        {
            description: 'first one selected: the second one',
            selected: { source: SOUTH.source, id: SOUTH.id },
            expected: MIDDLE,
        },
        {
            description: 'same id in the other source: not the same street',
            selected: { source: MIDDLE.source, id: MIDDLE.id },
            expected: NORTH,
        },
        {
            description: 'last one selected: back to the first one',
            selected: { source: NORTH.source, id: NORTH.id },
            expected: SOUTH,
        },
        {
            description: 'selected street with nothing to correct: the first one',
            selected: { source: 'osm' as const, id: 99 },
            expected: SOUTH,
        },
    ])('$description', ({ selected, expected }) => {
        expect(nextStreetToCorrect(sorted, selected)).toEqual(expected);
    });

    test('nothing to correct: none', () => {
        expect(nextStreetToCorrect([], { source: 'osm', id: 3 })).toBeUndefined();
    });
});
