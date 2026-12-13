import { describe, expect, test } from 'vitest';
import type { Feature } from 'geojson';

import { DIFFERING_HIGHLIGHT_COLOR } from '../components/highlightedSegments.js';
import {
    OSM_HIGHLIGHT_COLORS,
    osmHighlightedStreets,
} from '../components/osmHighlightedStreets.js';

const street = (id: number, tags: Record<string, unknown>, code = 66032): Feature => ({
    type: 'Feature',
    id,
    geometry: {
        type: 'LineString',
        coordinates: [
            [0, 0],
            [1, 1],
        ],
    },
    properties: { ...tags, municipality_code: code },
});

const selected = street(1, { name: 'Avenue Victoria' });

describe('osmHighlightedStreets', () => {
    test.each([
        ['same name', street(2, { name: 'Avenue Victoria' }), OSM_HIGHLIGHT_COLORS.sameName],
        [
            'same name on one side',
            street(2, { name_left: 'Avenue Victoria', name_right: 'Rue A' }),
            OSM_HIGHLIGHT_COLORS.sameName,
        ],
        ['other name', street(2, { name: 'Avenue Clarke' }), undefined],
        ['other municipality', street(2, { name: 'Avenue Victoria' }, 66023), undefined],
    ])('%s', (_case, other, color) => {
        const highlighted = osmHighlightedStreets([selected, other], 1);
        expect(highlighted.find((s) => s.id === 2)?.properties?.color).toEqual(color);
        expect(highlighted[highlighted.length - 1]).toMatchObject({
            id: 1,
            properties: { color: OSM_HIGHLIGHT_COLORS.selected },
            geometry: selected.geometry,
        });
    });

    test('only the differing streets with the name of the selected one are red, not the selected one', () => {
        const highlighted = osmHighlightedStreets(
            [
                selected,
                street(2, { name: 'Avenue Victoria' }),
                street(3, { name: 'Avenue Victoria' }),
                street(4, { name: 'Avenue Clarke' }),
            ],
            1,
            [],
            [1, 3, 4]
        );
        expect(highlighted.map((s) => [s.id, s.properties?.color])).toEqual([
            [2, OSM_HIGHLIGHT_COLORS.sameName],
            [3, DIFFERING_HIGHLIGHT_COLOR],
            [1, OSM_HIGHLIGHT_COLORS.selected],
        ]);
    });

    test('streets grouped with the selected one have its color, whatever their name', () => {
        const highlighted = osmHighlightedStreets(
            [
                selected,
                street(2, { name: 'Avenue Clarke' }),
                street(3, { name: 'Avenue Victoria' }),
            ],
            1,
            [2]
        );
        expect(highlighted.map((s) => [s.id, s.properties?.color])).toEqual([
            [3, OSM_HIGHLIGHT_COLORS.sameName],
            [1, OSM_HIGHLIGHT_COLORS.selected],
            [2, OSM_HIGHLIGHT_COLORS.selected],
        ]);
    });

    test.each([
        [
            'two-way',
            0,
            false,
            [
                [0, 0],
                [1, 1],
            ],
        ],
        [
            'one-way in the way direction',
            1,
            true,
            [
                [0, 0],
                [1, 1],
            ],
        ],
        [
            'one-way against the way direction',
            -1,
            true,
            [
                [1, 1],
                [0, 0],
            ],
        ],
    ])('%s', (_case, oneway, arrows, coordinates) => {
        const [highlighted] = osmHighlightedStreets([street(1, { name: 'Rue A', oneway })], 1);
        expect(highlighted.properties?.arrows).toBe(arrows);
        expect(highlighted.geometry).toEqual({ type: 'LineString', coordinates });
    });

    test('no selected street', () => {
        expect(osmHighlightedStreets([selected], undefined)).toEqual([]);
    });
});
