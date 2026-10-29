import { describe, expect, test } from 'vitest';

import {
    areDiscriminatorsValid,
    matchingQoName,
    sectionsCollection,
    SECTION_COLORS,
    qoOnlyDiscriminators,
    uniqueSuggestions,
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
            discriminators: [],
        }));
        const colors = sectionsCollection(sections).features.map((f) => f.properties?.color);
        expect(colors).toEqual([...SECTION_COLORS, SECTION_COLORS[0]]);
    });
});

describe('uniqueSuggestions', () => {
    const rqrr = {
        discriminator: 'Havre-Aubert',
        source: 'rqrr' as const,
        streetName: 'Chemin des Buttes (Havre-Aubert)',
        distanceM: 125.4,
    };
    const rqa = {
        discriminator: 'Havre-Aubert',
        source: 'rqa' as const,
        streetName: 'Chemin du Phare (Havre-Aubert)',
        distanceM: 609,
    };
    const fatima = {
        discriminator: 'Fatima',
        source: 'rqa' as const,
        streetName: 'Route 199 (Fatima)',
        distanceM: 1953,
    };
    test.each([
        { name: 'none', suggestions: [], expected: [] },
        {
            name: 'same discriminator in both sources',
            suggestions: [rqrr, rqa, fatima],
            expected: [
                {
                    discriminator: 'Havre-Aubert',
                    sources: ['RQRR', 'RQA'],
                    distanceM: 125.4,
                    title: 'RQRR : Chemin des Buttes (Havre-Aubert), 125 m\nRQA : Chemin du Phare (Havre-Aubert), 609 m',
                },
                {
                    discriminator: 'Fatima',
                    sources: ['RQA'],
                    distanceM: 1953,
                    title: 'RQA : Route 199 (Fatima), 1953 m',
                },
            ],
        },
    ])('$name', ({ suggestions, expected }) => {
        expect(uniqueSuggestions(suggestions)).toEqual(expected);
    });
});

describe('qoOnlyDiscriminators', () => {
    test.each([
        { name: 'same spelling', qo: ['Cap-aux-Meules'], former: ['Cap-aux-Meules'], expected: [] },
        {
            name: 'case and spaces',
            qo: [' cap-aux-meules'],
            former: ['Cap-aux-Meules'],
            expected: [],
        },
        {
            name: 'different spelling',
            qo: ['Havre-Aubert'],
            former: ["L'Île-du-Havre-Aubert"],
            expected: ['Havre-Aubert'],
        },
        { name: 'no former municipality', qo: ['Fatima'], former: [], expected: ['Fatima'] },
    ])('$name', ({ qo, former, expected }) => {
        expect(qoOnlyDiscriminators(qo, former)).toEqual(expected);
    });
});

describe('matchingQoName', () => {
    const massé: [string, string][] = [
        ["chemin masse (l'ile-du-havre-aubert)", "Chemin Massé (L'Île-du-Havre-Aubert)"],
        ['chemin masse (fatima)', 'Chemin Massé (Fatima)'],
    ];
    const withoutDiscriminator: [string, string][] = [['chemin masse', 'Chemin Massé'], ...massé];
    test.each([
        {
            name: 'contained, accents ignored',
            names: massé,
            d: 'Havre-Aubert',
            expected: "chemin masse (l'ile-du-havre-aubert)",
        },
        {
            name: 'same, case ignored',
            names: massé,
            d: 'FATIMA ',
            expected: 'chemin masse (fatima)',
        },
        { name: 'containing', names: massé, d: 'Fatima-Ouest', expected: 'chemin masse (fatima)' },
        { name: 'none matching', names: massé, d: 'Cap-aux-Meules', expected: undefined },
        {
            name: 'name without discriminator otherwise',
            names: withoutDiscriminator,
            d: 'Cap-aux-Meules',
            expected: 'chemin masse',
        },
        { name: 'empty discriminator', names: massé, d: '', expected: undefined },
        { name: 'no name', names: [], d: 'Fatima', expected: undefined },
    ])('$name', ({ names, d, expected }) => {
        expect(matchingQoName(names, d)).toBe(expected);
    });
});
