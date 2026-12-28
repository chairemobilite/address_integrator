import { describe, expect, test } from 'vitest';
import type { Feature, GeoJsonProperties } from 'geojson';

import { distance } from '@turf/turf';

import { osmNodesToAdd, tagValueLists } from '../components/osmNodesToAdd.js';

/** Combined address at (-61.5, 47.6), or at these coordinates, not in OSM, to add as a node, with these properties
 * replaced */
const address = (properties: GeoJsonProperties, coordinates = [-61.5, 47.6]): Feature => ({
    type: 'Feature',
    properties: {
        combinee: true,
        osm: 'absente',
        ajout_osm: 'noeud',
        numero: 50,
        rue: 'Chemin Principal',
        code_postal: 'G4T 6A6',
        ville: 'Grosse-Île',
        ...properties,
    },
    geometry: { type: 'Point', coordinates },
});

const tags = {
    'addr:housenumber': '50',
    'addr:street': 'Chemin Principal',
    'addr:postcode': 'G4T 6A6',
    'addr:city': 'Grosse-Île',
};

/** Options of `osmNodesToAdd` copying the postal codes and the units */
const WITH_ALL = { withPostcode: true, withUnits: true };

/** No address left out */
const NONE_SKIPPED = {
    sans_code_postal: 0,
    plusieurs_codes_postaux: 0,
    ville_a_choisir: 0,
    plusieurs_points: 0,
    portes_distinctes: 0,
    a_placer: 0,
    plusieurs_rues: 0,
    point_hors_role: 0,
    liste_trop_longue: 0,
};

describe('osmNodesToAdd', () => {
    test.each<[string, GeoJsonProperties, Record<string, string> | undefined, string | undefined]>([
        ['to add as a node', {}, tags, undefined],
        ['civic suffix', { suffixe: 'A' }, { ...tags, 'addr:housenumber': '50A' }, undefined],
        ['units', { unites: '1, 2, 3' }, { ...tags, 'addr:flats': '1;2;3' }, undefined],
        [
            'units and the address without unit',
            { unites: '1, 2, 3', sans_unite: true },
            { ...tags, 'addr:flats': ';1;2;3' },
            undefined,
        ],
        [
            'street in sections: its discriminator',
            { rue: 'Chemin Central (Havre-aux-Maisons)', ville: 'Havre-aux-Maisons' },
            { ...tags, 'addr:street': 'Chemin Central', 'addr:city': 'Havre-aux-Maisons' },
            undefined,
        ],
        [
            'in a former municipality',
            { ville: 'Laval', ancienne_municipalite: 'Chomedey' },
            { ...tags, 'addr:city': 'Laval', 'addr:suburb': 'Chomedey' },
            undefined,
        ],
        [
            'in a borough',
            { ville: 'Montréal', arrondissement: 'Lachine' },
            { ...tags, 'addr:city': 'Montréal', 'addr:borough': 'Lachine' },
            undefined,
        ],
        [
            'one of the distinct doors of its civic number',
            { portes_distinctes: true },
            undefined,
            'portes_distinctes',
        ],
        [
            'without city',
            { ville: null },
            {
                'addr:housenumber': '50',
                'addr:street': 'Chemin Principal',
                'addr:postcode': 'G4T 6A6',
            },
            undefined,
        ],
        ['in a building with an entrance (iD)', { ajout_osm: 'porte' }, undefined, undefined],
        ['already in OSM', { osm: 'presente', ajout_osm: null }, undefined, undefined],
        ['not combined', { combinee: false }, undefined, undefined],
        ['without postal code', { code_postal: null }, undefined, 'sans_code_postal'],
        [
            'addr:city to choose by hand',
            { ville: 'Havre-aux-Maisons', ville_a_choisir: ['Pointe-aux-Loups'] },
            undefined,
            'ville_a_choisir',
        ],
        [
            'several postal codes',
            { code_postal: 'G4T 6A6, G4T 6A7' },
            undefined,
            'plusieurs_codes_postaux',
        ],
    ])('%s', (_, properties, expectedTags, skippedReason) => {
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address(properties)] },
            WITH_ALL
        );
        expect(nodes.features.map((node) => node.properties)).toEqual(
            expectedTags ? [expectedTags] : []
        );
        expect(skipped).toEqual(
            skippedReason ? { ...NONE_SKIPPED, [skippedReason]: 1 } : NONE_SKIPPED
        );
    });

    test.each([
        { description: 'left out', a_placer: true, placedOnly: true, added: 0, leftOut: 1 },
        { description: 'copied for iD', a_placer: true, placedOnly: false, added: 1, leftOut: 0 },
        { description: 'placed', a_placer: false, placedOnly: true, added: 1, leftOut: 0 },
    ])('point not placed on its door: $description', ({ a_placer, placedOnly, added, leftOut }) => {
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address({ a_placer })] },
            { placedOnly }
        );
        expect(nodes.features).toHaveLength(added);
        expect(skipped).toEqual({ ...NONE_SKIPPED, a_placer: leftOut });
    });

    test.each([
        { description: 'left out', placedOnly: true, added: 0, leftOut: 1 },
        { description: 'copied for iD', placedOnly: false, added: 1, leftOut: 0 },
    ])('unit on several streets: $description', ({ placedOnly, added, leftOut }) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({ a_placer: false, plusieurs_rues: true })],
            },
            { placedOnly }
        );
        expect(nodes.features).toHaveLength(added);
        expect(skipped).toEqual({ ...NONE_SKIPPED, plusieurs_rues: leftOut });
    });

    test.each([
        { description: 'left out', placedOnly: true, added: 0, leftOut: 1 },
        { description: 'copied for iD', placedOnly: false, added: 1, leftOut: 0 },
    ])(
        'point moved by hand, not the one of a unit: $description',
        ({ placedOnly, added, leftOut }) => {
            const { nodes, skipped } = osmNodesToAdd(
                {
                    type: 'FeatureCollection',
                    features: [address({ a_placer: false, point_hors_role: true })],
                },
                { placedOnly }
            );
            expect(nodes.features).toHaveLength(added);
            expect(skipped).toEqual({ ...NONE_SKIPPED, point_hors_role: leftOut });
        }
    );

    test('an address on several points stays left out when one of them is not placed on its door', () => {
        const features = [
            address({ a_placer: false }),
            address({ a_placer: true }, [-61.501, 47.6]),
        ];
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features },
            { placedOnly: true }
        );
        expect(nodes.features).toEqual([]);
        expect(skipped).toEqual({ ...NONE_SKIPPED, plusieurs_points: 1 });
    });

    test('units: no addr:flats without withUnits', () => {
        const { nodes } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({ unites: '1, 2', sans_unite: true })],
            },
            { withPostcode: true }
        );
        expect(nodes.features.map((node) => node.properties)).toEqual([tags]);
    });

    // Two property registry units with the same address (e.g. the units of a lot): one node on the same point
    test.each<[string, number[], number, string | undefined]>([
        ['same point', [-61.5, 47.6], 1, undefined],
        ['within the tolerance', [-61.50006, 47.6], 1, undefined],
        ['distinct points', [-61.5003, 47.6], 0, 'plusieurs_points'],
    ])('two units, %s', (_, otherCoordinates, nodeCount, skippedReason) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({}), address({ id_provinc: 'other' }, otherCoordinates)],
            },
            WITH_ALL
        );
        expect(nodes.features).toHaveLength(nodeCount);
        expect(skipped).toEqual(
            skippedReason ? { ...NONE_SKIPPED, [skippedReason]: 1 } : NONE_SKIPPED
        );
    });

    // Distinct civic numbers on the same point, with the same other tags: one node with their housenumbers
    test.each([
        {
            description: 'civic number and suffix',
            others: [{ suffixe: 'A' }],
            housenumbers: '50;50A',
        },
        {
            description: 'several civic numbers, in numeric order',
            others: [{ numero: 100 }, { numero: 6 }, { numero: 52 }],
            housenumbers: '6;50;52;100',
        },
    ])('same point, $description', ({ others, housenumbers }) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({}), ...others.map((properties) => address(properties))],
            },
            WITH_ALL
        );
        expect(nodes.features.map((node) => node.properties?.['addr:housenumber'])).toEqual([
            housenumbers,
        ]);
        expect(nodes.features[0].geometry.coordinates).toEqual([-61.5, 47.6]);
        expect(skipped).toEqual(NONE_SKIPPED);
    });

    // Distinct civic numbers on the same point, with other tags: a node each, 1 m apart from west to east, centred
    // on the point
    test.each([
        {
            description: 'units of one of them',
            other: { suffixe: 'B' },
            first: { unites: '1' },
            expected: [
                { 'addr:housenumber': '50', 'addr:flats': '1' },
                { 'addr:housenumber': '50B' },
            ],
        },
        {
            description: 'another street',
            other: { numero: 12, rue: 'Chemin Secondaire' },
            first: {},
            expected: [
                { 'addr:housenumber': '12', 'addr:street': 'Chemin Secondaire' },
                { 'addr:housenumber': '50', 'addr:street': 'Chemin Principal' },
            ],
        },
    ])('same point, $description: two nodes', ({ other, first, expected }) => {
        const point = [-61.5, 47.6];
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address(other), address(first)] },
            WITH_ALL
        );
        expect(nodes.features).toHaveLength(2);
        nodes.features.forEach((node, index) => {
            expect(node.properties).toMatchObject(expected[index]);
            // The units of a civic number are not on the node of the other one
            expect(node.properties?.['addr:flats']).toBe(
                (expected[index] as Record<string, string>)['addr:flats']
            );
        });
        const [west, east] = nodes.features;
        expect(distance(west, east, { units: 'meters' })).toBeCloseTo(1, 2);
        expect(distance(west, point, { units: 'meters' })).toBeCloseTo(0.5, 2);
        expect(west.geometry.coordinates[0]).toBeLessThan(east.geometry.coordinates[0]);
        expect(west.geometry.coordinates[1]).toBeCloseTo(point[1], 9);
        expect(skipped).toEqual(NONE_SKIPPED);
    });

    // Civic numbers of 4 digits on the same point: 51 make a list of 254 characters with their semicolons, the
    // longest one in an OSM tag; with one more, none is copied
    test.each([
        { count: 51, nodeCount: 1, skipped: 0 },
        { count: 52, nodeCount: 0, skipped: 52 },
    ])(
        'same point, list of $count civic numbers',
        ({ count, nodeCount, skipped: skippedCount }) => {
            const { nodes, skipped } = osmNodesToAdd(
                {
                    type: 'FeatureCollection',
                    features: Array.from({ length: count }, (_, index) =>
                        address({ numero: 1000 + index })
                    ),
                },
                WITH_ALL
            );
            expect(nodes.features).toHaveLength(nodeCount);
            expect(skipped).toEqual({ ...NONE_SKIPPED, liste_trop_longue: skippedCount });
        }
    );

    // Units of 3 digits: 64 make an `addr:flats` of 255 characters with their semicolons, the longest one in an OSM
    // tag; with one more, the address is not copied
    test.each([
        { count: 64, nodeCount: 1, skipped: 0 },
        { count: 65, nodeCount: 0, skipped: 1 },
    ])('list of $count units', ({ count, nodeCount, skipped: skippedCount }) => {
        const unites = Array.from({ length: count }, (_, index) => 100 + index).join(', ');
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address({ unites })] },
            WITH_ALL
        );
        expect(nodes.features).toHaveLength(nodeCount);
        expect(skipped).toEqual({ ...NONE_SKIPPED, liste_trop_longue: skippedCount });
    });

    // Without the postal codes, they neither are copied nor leave addresses out
    test.each<[string, GeoJsonProperties]>([
        ['one postal code', {}],
        ['without postal code', { code_postal: null }],
        ['several postal codes', { code_postal: 'G4T 6A6, G4T 6A7' }],
    ])('without the postal codes, %s', (_, properties) => {
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address(properties)] },
            { withPostcode: false }
        );
        expect(nodes.features.map((node) => node.properties)).toEqual([
            { ...tags, 'addr:postcode': undefined },
        ]);
        expect(skipped).toEqual(NONE_SKIPPED);
    });
});

describe('tagValueLists', () => {
    // 100 units of 4 characters: 499 characters in one list
    const units = Array.from({ length: 100 }, (_, index) => `L${100 + index}`);
    test.each([
        { description: 'no value', values: [], expected: [] },
        { description: 'a short list', values: ['1', '2', '3'], expected: ['1;2;3'] },
        {
            description: 'a list too long for one tag, in lists of at most 255 characters',
            values: units,
            // 51 units and their 50 separators are 254 characters
            expected: [units.slice(0, 51).join(';'), units.slice(51).join(';')],
        },
    ])('$description', ({ values, expected }) => {
        const lists = tagValueLists(values);
        expect(lists).toEqual(expected);
        expect(lists.every((list) => list.length <= 255)).toBe(true);
    });
});
