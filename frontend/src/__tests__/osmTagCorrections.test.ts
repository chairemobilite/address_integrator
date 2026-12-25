import { describe, expect, test } from 'vitest';
import type { GeoJsonProperties } from 'geojson';

import { osmTagCorrections } from '../components/osmTagCorrections.js';

describe('osmTagCorrections', () => {
    test.each<[string, GeoJsonProperties, boolean, Record<string, string> | undefined, number]>([
        [
            'missing postal code and city',
            { osm_tags_manquants: ['addr:postcode', 'addr:city'] },
            true,
            { osm_id: 'node/1', 'addr:postcode': 'G4T 6A6', 'addr:city': 'Grosse-Île' },
            0,
        ],
        [
            'missing postal code and city, without the postal codes',
            { osm_tags_manquants: ['addr:postcode', 'addr:city'] },
            false,
            { osm_id: 'node/1', 'addr:city': 'Grosse-Île' },
            0,
        ],
        [
            'missing postal code only, without the postal codes',
            { osm_tags_manquants: ['addr:postcode'], code_postal: 'G4T 6A6, G4T 6A7' },
            false,
            undefined,
            0,
        ],
        [
            'missing city, discriminator of the street',
            { osm_tags_manquants: ['addr:city'], ville: 'Cap-aux-Meules' },
            true,
            { osm_id: 'node/1', 'addr:city': 'Cap-aux-Meules' },
            0,
        ],
        [
            'missing city to choose by hand',
            {
                osm_tags_manquants: ['addr:postcode', 'addr:city'],
                ville: 'Havre-aux-Maisons',
                ville_a_choisir: ['Pointe-aux-Loups'],
            },
            true,
            { osm_id: 'node/1', 'addr:postcode': 'G4T 6A6' },
            0,
        ],
        [
            'missing former municipality only',
            { osm_tags_manquants: ['addr:suburb'], ancienne_municipalite: 'Chomedey' },
            true,
            { osm_id: 'node/1', 'addr:suburb': 'Chomedey' },
            0,
        ],
        [
            'missing borough only',
            { osm_tags_manquants: ['addr:borough'], arrondissement: 'Lachine' },
            true,
            { osm_id: 'node/1', 'addr:borough': 'Lachine' },
            0,
        ],
        [
            'missing postal code, former municipality already in OSM',
            { osm_tags_manquants: ['addr:postcode'], ancienne_municipalite: 'Chomedey' },
            true,
            { osm_id: 'node/1', 'addr:postcode': 'G4T 6A6' },
            0,
        ],
        [
            'missing postal code, several RQA postal codes',
            { osm_tags_manquants: ['addr:postcode'], code_postal: 'G4T 6A6, G4T 6A7' },
            true,
            undefined,
            1,
        ],
        [
            'every unit missing',
            { unites: '1, 2', osm_unites_manquantes: ['1', '2'] },
            true,
            { osm_id: 'node/1', 'addr:flats': '1;2' },
            0,
        ],
        [
            'every unit missing, with the address without unit',
            { unites: '1, 2', osm_unites_manquantes: ['1', '2'], sans_unite: true },
            true,
            { osm_id: 'node/1', 'addr:flats': ';1;2' },
            0,
        ],
        // The other units are on the OSM address or on their own nodes
        [
            'some units missing',
            { unites: '1, 2', osm_unites_manquantes: ['2'] },
            true,
            undefined,
            0,
        ],
        // Another postal code or city is corrected by hand
        ['other postal code only', { osm_code_postal: 'G4T 6B5' }, true, undefined, 0],
        [
            'farther than the tolerance',
            { osm: 'a_corriger', osm_tags_manquants: ['addr:city'] },
            true,
            undefined,
            0,
        ],
    ])('%s', (_, properties, withPostcode, expected, skipped) => {
        const result = osmTagCorrections(
            {
                type: 'FeatureCollection',
                features: [
                    {
                        type: 'Feature',
                        properties: {
                            osm: 'a_completer',
                            osm_id: 'node/1',
                            code_postal: 'G4T 6A6',
                            ville: 'Grosse-Île',
                            ...properties,
                        },
                        geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
                    },
                ],
            },
            withPostcode
        );
        expect(result.corrections.features.map((f) => f.properties)).toEqual(
            expected ? [expected] : []
        );
        expect(result.skipped).toBe(skipped);
    });
});
