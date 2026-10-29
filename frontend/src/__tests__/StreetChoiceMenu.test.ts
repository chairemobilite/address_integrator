import { describe, expect, test } from 'vitest';
import type { MapGeoJSONFeature } from 'maplibre-gl';

import { streetChoices } from '../components/StreetChoiceMenu.js';
import { OSM_STREETS_LAYER } from '../components/OsmStreets.js';
import { RQRR_CLICK_LAYER } from '../components/RqrrRoadSegments.js';

const feature = (layerId: string, id: unknown, properties: Record<string, unknown>) =>
    ({ id, layer: { id: layerId }, properties }) as unknown as MapGeoJSONFeature;

describe('streetChoices', () => {
    test.each([
        { title: 'no feature', features: [], expected: [] },
        {
            title: 'OSM name, else left name',
            features: [
                feature(OSM_STREETS_LAYER, 1, { name: 'Chemin Massé' }),
                feature(OSM_STREETS_LAYER, 2, { name_left: 'Rue A', name_right: 'Rue B' }),
            ],
            expected: [
                { source: 'osm', id: 1, name: 'Chemin Massé' },
                { source: 'osm', id: 2, name: 'Rue A / Rue B' },
            ],
        },
        {
            title: 'RQRR sides once when equal, without name, duplicates and non-numeric ids removed',
            features: [
                feature(RQRR_CLICK_LAYER, 3, {
                    odonyme_gauche: 'Chemin Massé',
                    odonyme_droite: 'Chemin Massé',
                }),
                feature(RQRR_CLICK_LAYER, 3, { odonyme_gauche: 'Chemin Massé' }),
                feature(RQRR_CLICK_LAYER, 4, {}),
                feature(RQRR_CLICK_LAYER, 'x', {}),
            ],
            expected: [
                { source: 'rqrr', id: 3, name: 'Chemin Massé' },
                { source: 'rqrr', id: 4, name: '(sans nom)' },
            ],
        },
        {
            title: 'same id in both sources kept',
            features: [
                feature(OSM_STREETS_LAYER, 5, { name: 'Rue A' }),
                feature(RQRR_CLICK_LAYER, 5, { odonyme_gauche: 'Rue A' }),
            ],
            expected: [
                { source: 'osm', id: 5, name: 'Rue A' },
                { source: 'rqrr', id: 5, name: 'Rue A' },
            ],
        },
    ])('$title', ({ features, expected }) => {
        expect(streetChoices(features)).toEqual(expected);
    });
});
