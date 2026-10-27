import { describe, expect, test } from 'vitest';

import {
    areDiscriminatorsValid,
    sectionsCollection,
    SECTION_COLORS,
} from '../components/SplitStreet.js';

describe('areDiscriminatorsValid', () => {
    test.each([
        { discriminators: ['Havre-Aubert', 'Cap-aux-Meules'], expected: true },
        { discriminators: ['Havre-Aubert', ''], expected: false },
        { discriminators: ['Havre-Aubert', '  '], expected: false },
        { discriminators: ['Havre-Aubert', ' havre-aubert '], expected: false },
        { discriminators: [], expected: true },
    ])('$discriminators', ({ discriminators, expected }) => {
        expect(areDiscriminatorsValid(discriminators)).toBe(expected);
    });
});

describe('sectionsCollection', () => {
    test('one colored feature per section, colors cycling', () => {
        const geometry = { type: 'MultiLineString' as const, coordinates: [] };
        const sections = Array.from({ length: SECTION_COLORS.length + 1 }, (_, i) => ({
            segmentIds: [String(i)],
            geometry,
        }));
        const colors = sectionsCollection(sections).features.map((f) => f.properties?.color);
        expect(colors).toEqual([...SECTION_COLORS, SECTION_COLORS[0]]);
    });
});
