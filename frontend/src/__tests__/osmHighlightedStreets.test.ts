import { describe, expect, test } from 'vitest';
import type { Feature } from 'geojson';

import {
    OSM_HIGHLIGHT_COLORS,
    osmHighlightedStreets,
} from '../components/osmHighlightedStreets.js';

const street = (id: number, tags: Record<string, string>, code = 66032): Feature => ({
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

    test('no selected street', () => {
        expect(osmHighlightedStreets([selected], undefined)).toEqual([]);
    });
});
