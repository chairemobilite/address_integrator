import { describe, expect, test } from 'vitest';

import type { StreetDifference } from '../components/combinedStreetModels.js';
import { inCorrectionOrder, nextStreetToCorrect } from '../components/streetsToCorrect.js';

const street = (source: 'rqrr' | 'osm', id: number, south: number): StreetDifference => ({
    source,
    id,
    bounds: [-73.6, south, -73.5, south + 0.01],
});

const SOUTH = street('osm', 3, 45.1);
const MIDDLE = street('rqrr', 3, 45.2);
const NORTH = street('rqrr', 7, 45.3);
/** Street between `MIDDLE` and `NORTH` that left the list, its difference being decided */
const DECIDED = street('osm', 99, 45.25);
/** As sent by the server: differences then streets with an error, in no order */
const STREETS = [NORTH, SOUTH, MIDDLE];

describe('inCorrectionOrder', () => {
    test('sorts the streets by their south end, in a new list', () => {
        expect(inCorrectionOrder(STREETS)).toEqual([SOUTH, MIDDLE, NORTH]);
        expect(STREETS).toEqual([NORTH, SOUTH, MIDDLE]);
    });

    test('sorts the streets to split first, then those missing an official name, then the others', () => {
        const other = { ...SOUTH, step: 'other' as const };
        const officialName = { ...MIDDLE, step: 'official_name' as const };
        const northSplit = { ...NORTH, step: 'split' as const };
        const southSplit = { ...street('osm', 8, 45.15), step: 'split' as const };
        expect(inCorrectionOrder([other, officialName, northSplit, southSplit])).toEqual([
            southSplit,
            northSplit,
            officialName,
            other,
        ]);
    });
});

describe('nextStreetToCorrect', () => {
    const sorted = inCorrectionOrder(STREETS);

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
        {
            description: 'last stop decided, still selected: the first one north of it',
            selected: { source: DECIDED.source, id: DECIDED.id },
            lastStop: DECIDED,
            expected: NORTH,
        },
        {
            description: 'last stop decided, nothing selected: the first one north of it',
            selected: undefined,
            lastStop: DECIDED,
            expected: NORTH,
        },
        {
            description: 'last stop decided, the northernmost: back to the first one',
            selected: undefined,
            lastStop: street('osm', 98, 45.9),
            expected: SOUTH,
        },
        {
            description: 'selected street to correct, another last stop: after the selected one',
            selected: { source: SOUTH.source, id: SOUTH.id },
            lastStop: DECIDED,
            expected: MIDDLE,
        },
    ])('$description', ({ selected, lastStop, expected }) => {
        expect(nextStreetToCorrect(sorted, selected, lastStop)).toEqual(expected);
    });

    test('last stop decided in a step: the first one north of it in the step, before the next steps', () => {
        const split = (id: number, south: number) => ({
            ...street('rqrr', id, south),
            step: 'split' as const,
        });
        const [southSplit, northSplit] = [split(10, 45.4), split(11, 45.6)];
        const steps = inCorrectionOrder([...STREETS, northSplit, southSplit]);
        expect(nextStreetToCorrect(steps, undefined, split(99, 45.5))).toEqual(northSplit);
        // The last street to split was decided: on to the next step
        expect(nextStreetToCorrect(steps, undefined, split(99, 45.7))).toEqual(SOUTH);
    });

    test('nothing to correct: none', () => {
        expect(nextStreetToCorrect([], { source: 'osm', id: 3 })).toBeUndefined();
    });
});
