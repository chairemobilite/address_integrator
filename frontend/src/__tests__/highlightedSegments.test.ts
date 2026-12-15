import { describe, expect, test } from 'vitest';
import type { Feature } from 'geojson';

import {
    DIFFERING_HIGHLIGHT_COLOR,
    RQRR_HIGHLIGHT_COLORS,
    highlightedSegments,
    segmentIdsNamed,
} from '../components/highlightedSegments.js';

/** Segment with the same street name on both sides */
const segment = (id: number, name: string, discriminator: string | null, code = 65005): Feature => {
    const side = {
        odonyme: discriminator ? `${name} (${discriminator})` : name,
        odonyme_sans_discriminant: name,
        discriminant: discriminator,
        municipality_code: code,
    };
    return {
        type: 'Feature',
        id,
        geometry: { type: 'LineString', coordinates: [] },
        properties: Object.fromEntries(
            ['gauche', 'droite'].flatMap((s) =>
                Object.entries(side).map(([key, value]) => [`${key}_${s}`, value])
            )
        ),
    };
};

const selected = segment(1, 'Rue Saint-Louis', 'Lachine');

describe('highlightedSegments', () => {
    test.each([
        [
            'same name and discriminator',
            segment(2, 'Rue Saint-Louis', 'Lachine'),
            RQRR_HIGHLIGHT_COLORS.sameName,
        ],
        [
            'other discriminator',
            segment(2, 'Rue Saint-Louis', 'Pierrefonds'),
            RQRR_HIGHLIGHT_COLORS.otherDiscriminator,
        ],
        [
            'no discriminator',
            segment(2, 'Rue Saint-Louis', null),
            RQRR_HIGHLIGHT_COLORS.otherDiscriminator,
        ],
        ['other municipality', segment(2, 'Rue Saint-Louis', 'Lachine', 66023), undefined],
        ['other name', segment(2, 'Rue Saint-Paul', 'Lachine'), undefined],
    ])('%s', (_case, other, color) => {
        const highlighted = highlightedSegments([selected, other], 1);
        expect(highlighted.find((s) => s.id === 2)?.properties?.color).toEqual(color);
        expect(highlighted[highlighted.length - 1]).toMatchObject({
            id: 1,
            properties: { color: RQRR_HIGHLIGHT_COLORS.selected },
        });
    });

    test('only the differing segments related to the selected one are highlighted with it, in red', () => {
        const highlighted = highlightedSegments(
            [
                selected,
                segment(2, 'Rue Saint-Louis', 'Lachine'),
                segment(3, 'Rue Saint-Louis', 'Lachine'),
                segment(4, 'Rue Saint-Paul', null),
            ],
            1,
            [],
            [1, 3, 4]
        );
        expect(highlighted.map((s) => [s.id, s.properties?.color])).toEqual([
            [3, DIFFERING_HIGHLIGHT_COLOR],
            [1, RQRR_HIGHLIGHT_COLORS.selected],
        ]);
    });

    test('all the segments related to the selected one are highlighted when none of them differs', () => {
        const highlighted = highlightedSegments(
            [
                selected,
                segment(2, 'Rue Saint-Louis', 'Lachine'),
                segment(4, 'Rue Saint-Paul', null),
            ],
            1,
            [],
            [1, 4]
        );
        expect(highlighted.map((s) => [s.id, s.properties?.color])).toEqual([
            [2, RQRR_HIGHLIGHT_COLORS.sameName],
            [1, RQRR_HIGHLIGHT_COLORS.selected],
        ]);
    });

    test('segments grouped with the selected one have its color, whatever their name', () => {
        const highlighted = highlightedSegments(
            [
                selected,
                segment(2, 'Rue Saint-Louis', 'Lachine'),
                segment(3, 'Rue Saint-Paul', null),
                segment(4, 'Rue Saint-Louis', 'Lachine'),
            ],
            1,
            [2, 3]
        );
        expect(highlighted.map((s) => [s.id, s.properties?.color])).toEqual([
            [4, RQRR_HIGHLIGHT_COLORS.sameName],
            [1, RQRR_HIGHLIGHT_COLORS.selected],
            [2, RQRR_HIGHLIGHT_COLORS.selected],
            [3, RQRR_HIGHLIGHT_COLORS.selected],
        ]);
    });

    test('no discriminator on the selected segment: no other discriminator highlight', () => {
        const highlighted = highlightedSegments(
            [segment(1, 'Rue Saint-Louis', null), segment(2, 'Rue Saint-Louis', 'Lachine')],
            1
        );
        expect(highlighted.map((s) => s.id)).toEqual([1]);
    });

    test.each([
        [
            '0',
            [
                [0, 0],
                [1, 1],
            ],
        ],
        [
            '1',
            [
                [0, 0],
                [1, 1],
            ],
        ],
        [
            '2',
            [
                [1, 1],
                [0, 0],
            ],
        ],
    ])('sens_circulation %s: drawn in the traffic direction', (sensCirculation, coordinates) => {
        const oneWay: Feature = {
            ...selected,
            geometry: {
                type: 'LineString',
                coordinates: [
                    [0, 0],
                    [1, 1],
                ],
            },
            properties: { ...selected.properties, sens_circulation: sensCirculation },
        };
        expect(highlightedSegments([oneWay], 1)[0].geometry).toEqual({
            type: 'LineString',
            coordinates,
        });
    });

    test.each([
        ['0', false],
        ['1', true],
        ['2', true],
        ['3', false],
    ])('sens_circulation %s: arrows %s', (sensCirculation, arrows) => {
        const segment: Feature = {
            ...selected,
            properties: { ...selected.properties, sens_circulation: sensCirculation },
        };
        expect(highlightedSegments([segment], 1)[0].properties?.arrows).toBe(arrows);
    });

    test('no selected segment', () => {
        expect(highlightedSegments([selected], undefined)).toEqual([]);
    });
});

describe('segmentIdsNamed', () => {
    const segments = [
        segment(1, 'Rue Saint-Louis', 'Lachine'),
        segment(2, 'Rue Saint-Louis', null),
        segment(3, 'Rue Cléophas-Charbonneau', null),
    ];
    test.each([
        { description: 'no name', names: [], expected: [] },
        { description: 'name without discriminator', names: ['Rue Saint-Louis'], expected: [1, 2] },
        {
            description: 'name with its discriminator',
            names: ['Rue Saint-Louis (Lachine)'],
            expected: [1],
        },
        {
            description: 'several names, one unknown',
            names: ['Rue Cléophas-Charbonneau', 'Rue Inconnue'],
            expected: [3],
        },
    ])('$description', ({ names, expected }) => {
        expect(segmentIdsNamed(segments, names)).toEqual(expected);
    });
});
