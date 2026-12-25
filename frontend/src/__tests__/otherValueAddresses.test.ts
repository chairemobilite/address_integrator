import { describe, expect, test } from 'vitest';
import type { Feature, GeoJsonProperties, Point } from 'geojson';

import { otherValueAddresses } from '../components/otherValueAddresses.js';

const MUNICIPALITY_CODE = 1042;

const address = (etiquette: string, properties: GeoJsonProperties = {}): Feature<Point> => ({
    type: 'Feature',
    properties: {
        combinee: true,
        code: MUNICIPALITY_CODE,
        etiquette,
        odonyme: 'Chemin Head',
        osm: 'a_completer',
        osm_id: 'node/1',
        code_postal: 'G4T 6A6',
        ville: 'Grosse-Île',
        ...properties,
    },
    geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
});

describe('otherValueAddresses', () => {
    test.each([
        {
            description: 'another postal code',
            properties: { osm_code_postal: 'G4T 9Z9' },
            isError: true,
        },
        {
            description: 'another former municipality',
            properties: { osm_ancienne_municipalite: 'Pont-Viau' },
            isError: true,
        },
        {
            description: 'another borough',
            properties: { osm_arrondissement: 'Verdun' },
            isError: true,
        },
        { description: 'another city', properties: { osm_ville: 'Fatima' }, isError: true },
        {
            description: 'another city, farther than the tolerance',
            properties: { osm: 'a_corriger', osm_ville: 'Fatima' },
            isError: true,
        },
        {
            description: 'missing tags only',
            properties: { osm_tags_manquants: ['addr:postcode', 'addr:city'] },
            isError: false,
        },
        {
            description: 'another city, accepted as it is by hand',
            properties: { osm: 'presente', osm_force: 'a_completer', osm_ville: 'Fatima' },
            isError: false,
        },
        {
            description: 'another city accepted as it is by hand, postal code to add',
            properties: {
                osm: 'a_completer',
                osm_force: 'a_completer',
                osm_ville: 'Fatima',
                osm_tags_manquants: ['addr:postcode'],
            },
            isError: false,
        },
        {
            description: 'of another municipality',
            properties: { osm_ville: 'Fatima', code: 1 },
            isError: false,
        },
    ])('$description', ({ properties, isError }) => {
        const feature = address('2', properties);
        expect(
            otherValueAddresses(
                { type: 'FeatureCollection', features: [feature] },
                MUNICIPALITY_CODE
            )
        ).toEqual(isError ? [feature] : []);
    });
});
