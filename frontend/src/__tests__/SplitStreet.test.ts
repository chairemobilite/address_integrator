import { createElement } from 'react';
import { describe, expect, test, vi } from 'vitest';
import { act, render } from '@testing-library/react';

import SplitStreet, {
    areDiscriminatorsValid,
    matchingQoName,
    mergedSections,
    proposedDiscriminators,
    sectionsCollection,
    SECTION_COLORS,
    qoOnlyDiscriminators,
    uniqueSuggestions,
} from '../components/SplitStreet.js';
import { request } from '../socket.js';

// jsdom does not provide ElementInternals (Web Awesome form controls)
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn() }));

describe('SplitStreet', () => {
    test('does not show on the map the sections received after the form closed', async () => {
        let sendSections: (sections: unknown) => void = () => {};
        vi.mocked(request).mockImplementation((event) =>
            event === 'rqrr.streetSections'
                ? new Promise((resolve) => {
                      sendSections = resolve as typeof sendSections;
                  })
                : Promise.resolve([])
        );
        const onSectionsChange = vi.fn();
        const { unmount } = render(
            createElement(SplitStreet, {
                municipalityCode: 1023,
                normalized: 'route 199',
                rqrrName: 'Route 199',
                onSectionsChange,
                onSplit: vi.fn(),
                onKeep: vi.fn(),
                onCancel: vi.fn(),
                onError: vi.fn(),
            })
        );
        unmount();
        await act(async () => sendSections([]));

        // Emptied when the form closes
        expect(onSectionsChange.mock.calls).toEqual([[undefined]]);
    });
});

describe('areDiscriminatorsValid', () => {
    test.each([
        { discriminators: ['Havre-Aubert', 'Cap-aux-Meules'], expected: true },
        { discriminators: ['Havre-Aubert', ''], expected: false },
        { discriminators: ['Havre-Aubert', '  '], expected: false },
        { discriminators: ['Havre-Aubert', ' havre-aubert '], expected: false },
        { discriminators: ['Havre-Aubert', 'Fatima', ' havre-aubert '], expected: true },
        { discriminators: [], expected: false },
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
            distancesM: [],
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
                    title: 'RQRR: Chemin des Buttes (Havre-Aubert), 125 m\nRQA: Chemin du Phare (Havre-Aubert), 609 m',
                },
                {
                    discriminator: 'Fatima',
                    sources: ['RQA'],
                    distanceM: 1953,
                    title: 'RQA: Route 199 (Fatima), 1953 m',
                },
            ],
        },
        {
            name: 'district crossed by the section',
            suggestions: [
                {
                    discriminator: 'Havre-Aubert',
                    source: 'district' as const,
                    streetName: 'former_municipality',
                    distanceM: 0,
                },
                rqrr,
            ],
            expected: [
                {
                    discriminator: 'Havre-Aubert',
                    sources: ['découpage', 'RQRR'],
                    distanceM: 0,
                    title: 'découpage: former_municipality, 0 m\nRQRR: Chemin des Buttes (Havre-Aubert), 125 m',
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

describe('proposedDiscriminators', () => {
    const geometry = { type: 'MultiLineString' as const, coordinates: [] };
    const near = (discriminator: string, distanceM: number) => ({
        discriminator,
        source: 'rqrr' as const,
        streetName: `37e Avenue (${discriminator})`,
        distanceM,
    });
    test.each([
        {
            description: 'far sections with their own nearest discriminator',
            sections: [
                { discriminators: [near('Fabreville', 10)], distancesM: [0, 5000] },
                { discriminators: [near('Laval-Ouest', 20)], distancesM: [5000, 0] },
            ],
            expected: ['Fabreville', 'Laval-Ouest'],
        },
        {
            description: 'far sections with the same nearest discriminator',
            sections: [
                { discriminators: [near('Chomedey', 10)], distancesM: [0, 5000] },
                {
                    discriminators: [near('Chomedey', 50), near('Vimont', 60)],
                    distancesM: [5000, 0],
                },
            ],
            expected: ['Chomedey', 'Chomedey'],
        },
        {
            description: 'close sections take the nearest discriminator of the two',
            sections: [
                { discriminators: [near('Chomedey', 300)], distancesM: [0, 400] },
                { discriminators: [near('Vimont', 30)], distancesM: [400, 0] },
                { discriminators: [near('Auteuil', 5)], distancesM: [3000, 3000, 0] },
            ],
            expected: ['Vimont', 'Vimont', 'Auteuil'],
        },
        {
            description: 'no discriminator near a far section',
            sections: [
                { discriminators: [near('Fabreville', 10)], distancesM: [0, 5000] },
                { discriminators: [], distancesM: [5000, 0] },
            ],
            expected: ['Fabreville', ''],
        },
    ])('$description', ({ sections, expected }) => {
        const withGeometry = sections.map((section, index) => ({
            ...section,
            segmentIds: [String(index)],
            geometry,
        }));
        expect(proposedDiscriminators(withGeometry)).toEqual(expected);
    });
});

describe('mergedSections', () => {
    test('sections with the same discriminator, ignoring case and spaces, are merged', () => {
        const sections = [{ segmentIds: ['1'] }, { segmentIds: ['2', '3'] }, { segmentIds: ['4'] }];
        expect(mergedSections(sections, [' Fabreville', 'Laval-Ouest', 'fabreville '])).toEqual([
            { discriminator: 'Fabreville', segmentIds: ['1', '4'] },
            { discriminator: 'Laval-Ouest', segmentIds: ['2', '3'] },
        ]);
    });
});
