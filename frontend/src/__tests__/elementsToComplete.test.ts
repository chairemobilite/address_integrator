import { describe, expect, test } from 'vitest';
import type { Feature, GeoJsonProperties, Point } from 'geojson';

import { elementsToComplete } from '../components/elementsToComplete.js';

const address = (etiquette: string, properties: GeoJsonProperties = {}): Feature<Point> => ({
    type: 'Feature',
    properties: {
        combinee: true,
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
const bothMissing = { osm_tags_manquants: ['addr:postcode', 'addr:city'] };
const suburbMissing = { osm_tags_manquants: ['addr:suburb'], ancienne_municipalite: 'Chomedey' };

/** Another OSM element with the address, without postal code */
const poi = {
    osm_id: 'node/2',
    osm_tags_manquants: ['addr:postcode'],
    osm_code_postal: null,
    osm_ville: null,
    osm_ancienne_municipalite: null,
    addr_street: null,
};

describe('elementsToComplete', () => {
    const element = {
        osmId: 'node/1',
        postcode: 'G4T 6A6',
        city: 'Grosse-Île',
        suburb: null,
        borough: null,
        otherStreet: null,
    };
    const poiElement = { ...element, osmId: 'node/2', city: null, labels: ['2 Chemin Head'] };
    const suburbOnly = { ...element, postcode: null, city: null, suburb: 'Chomedey' };
    test.each([
        {
            description: 'both missing',
            features: [address('2', bothMissing)],
            elements: [{ ...element, labels: ['2 Chemin Head'] }],
        },
        {
            description: 'postal code missing',
            features: [address('2', { osm_tags_manquants: ['addr:postcode'] })],
            elements: [{ ...element, city: null, labels: ['2 Chemin Head'] }],
        },
        {
            description: 'city missing',
            features: [address('2', { osm_tags_manquants: ['addr:city'] })],
            elements: [{ ...element, postcode: null, labels: ['2 Chemin Head'] }],
        },
        {
            description: 'former municipality missing',
            features: [address('2', suburbMissing)],
            elements: [{ ...suburbOnly, labels: ['2 Chemin Head'] }],
        },
        {
            description: 'borough missing',
            features: [
                address('2', { osm_tags_manquants: ['addr:borough'], arrondissement: 'Lachine' }),
            ],
            elements: [
                {
                    ...element,
                    postcode: null,
                    city: null,
                    borough: 'Lachine',
                    labels: ['2 Chemin Head'],
                },
            ],
        },
        {
            description: 'another borough in OSM, postal code missing: an error',
            features: [
                address('2', {
                    osm_tags_manquants: ['addr:postcode'],
                    arrondissement: 'Lachine',
                    osm_arrondissement: 'Verdun',
                }),
            ],
            elements: [],
        },
        {
            description: 'only another door to complete',
            features: [address('2', { osm_autres_elements: [{ ...poi, osm_entree: true }] })],
            elements: [poiElement],
        },
        {
            description: 'several addresses on the element, in two former municipalities',
            features: [
                address('2', suburbMissing),
                address('4', { ...suburbMissing, ancienne_municipalite: 'Pont-Viau' }),
            ],
            elements: [],
            leftOut: 1,
        },
        {
            description: 'another former municipality in OSM, postal code missing: an error',
            features: [
                address('2', {
                    osm_tags_manquants: ['addr:postcode'],
                    ancienne_municipalite: 'Chomedey',
                    osm_ancienne_municipalite: 'Pont-Viau',
                }),
            ],
            elements: [],
        },
        { description: 'nothing missing', features: [address('2')], elements: [] },
        {
            description: 'only units missing',
            features: [address('2', { unites: '1', osm_unites_manquantes: ['1'] })],
            elements: [],
        },
        {
            description: 'several addresses on the element, with the same values',
            features: [address('2', bothMissing), address('4', bothMissing)],
            elements: [{ ...element, labels: ['2 Chemin Head', '4 Chemin Head'] }],
        },
        {
            description: 'several addresses on the element, with another postal code',
            features: [
                address('2', bothMissing),
                address('4', { ...bothMissing, code_postal: 'G4T 6A7' }),
            ],
            elements: [],
            leftOut: 1,
        },
        {
            description: 'several RQA postal codes',
            features: [address('2', { ...bothMissing, code_postal: 'G4T 6A6, G4T 6A7' })],
            elements: [],
            leftOut: 1,
        },
        {
            description: 'another postal code in OSM, city missing: an error',
            features: [
                address('2', { osm_tags_manquants: ['addr:city'], osm_code_postal: 'G4T 9Z9' }),
            ],
            elements: [],
        },
        {
            description: 'farther than the tolerance',
            features: [address('2', { ...bothMissing, osm: 'a_corriger' })],
            elements: [],
        },
        {
            description: 'another city accepted as it is by hand, postal code missing',
            features: [
                address('2', {
                    osm_force: 'a_corriger',
                    osm_ville: 'Fatima',
                    osm_tags_manquants: ['addr:postcode'],
                }),
            ],
            elements: [{ ...element, city: null, labels: ['2 Chemin Head'] }],
        },
        {
            description: 'point of interest with another city, its door accepted as it is by hand',
            features: [
                address('2', {
                    osm: 'presente',
                    osm_force: 'a_corriger',
                    osm_autres_elements: [{ ...poi, osm_ville: 'Fatima' }],
                }),
            ],
            elements: [],
        },
        {
            description: 'point of interest behind a door with the whole address',
            features: [address('2', { osm: 'presente', osm_autres_elements: [poi] })],
            elements: [poiElement],
        },
        {
            description: 'point of interest behind a door to complete too',
            features: [address('2', { ...bothMissing, osm_autres_elements: [poi] })],
            elements: [{ ...element, labels: ['2 Chemin Head'] }, poiElement],
        },
        {
            description: 'point of interest on a street written another way',
            features: [
                address('2', {
                    osm: 'presente',
                    osm_autres_elements: [{ ...poi, addr_street: 'Chemin-Head' }],
                }),
            ],
            elements: [{ ...poiElement, otherStreet: 'Chemin-Head' }],
        },
        {
            description: 'point of interest with another city: an error, whatever its door',
            features: [
                address('2', {
                    osm: 'presente',
                    osm_autres_elements: [{ ...poi, osm_ville: 'Fatima' }],
                }),
            ],
            elements: [],
        },
        {
            description: 'point of interest behind a door with another postal code',
            features: [address('2', { osm_code_postal: 'G4T 9Z9', osm_autres_elements: [poi] })],
            elements: [poiElement],
        },
        {
            description: 'point of interest with two addresses, with another postal code',
            features: [
                address('2', { osm: 'presente', osm_autres_elements: [poi] }),
                address('4', {
                    osm: 'presente',
                    code_postal: 'G4T 6A7',
                    osm_autres_elements: [poi],
                }),
            ],
            elements: [],
            leftOut: 1,
        },
        { description: 'without address', features: [], elements: [] },
    ])('$description', ({ features, elements, leftOut = 0 }) => {
        expect(elementsToComplete({ type: 'FeatureCollection', features })).toEqual({
            elements,
            leftOut,
        });
    });
});
