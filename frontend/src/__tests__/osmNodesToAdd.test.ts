import { describe, expect, test } from 'vitest';
import type { Feature, GeoJsonProperties } from 'geojson';

import { distance } from '@turf/turf';

import { osmNodesToAdd } from '../components/osmNodesToAdd.js';

/** OSM tags of the address of `address` */
const tags = {
    'addr:housenumber': '50',
    'addr:street': 'Chemin Principal',
    'addr:postcode': 'G4T 6A6',
    'addr:city': 'Grosse-Île',
};

/** Combined address at (-61.5, 47.6), or at these coordinates, not in OSM, to add as a node, with these properties
 * replaced */
const address = (properties: GeoJsonProperties, coordinates = [-61.5, 47.6]): Feature => ({
    type: 'Feature',
    properties: {
        combinee: true,
        osm: 'absente',
        ajout_osm: 'noeud',
        code_postal: 'G4T 6A6',
        etiquettes_osm: tags,
        ...properties,
    },
    geometry: { type: 'Point', coordinates },
});

/** OSM tags of an address with the ones of `tags` replaced */
const withTags = (changes: Record<string, string>) => ({ etiquettes_osm: { ...tags, ...changes } });

const OTHER_TAGS = {
    ...tags,
    'addr:housenumber': '12A',
    'addr:street': 'Chemin Central',
    'addr:suburb': 'Fatima',
    'addr:borough': 'Lachine',
};

/** Options of `osmNodesToAdd` copying the postal codes */
const WITH_POSTCODES = { withPostcode: true };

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
        [
            'other tags',
            { numero: 50, rue: 'Chemin Principal', etiquettes_osm: OTHER_TAGS },
            OTHER_TAGS,
            undefined,
        ],
        [
            'one of the distinct doors of its civic number',
            { portes_distinctes: true },
            undefined,
            'portes_distinctes',
        ],
        [
            'decided without postal code',
            { code_postal: null, code_postal_inexistant: true, etiquettes_osm: OTHER_TAGS },
            OTHER_TAGS,
            undefined,
        ],
        [
            'on an approximate point',
            { erreur_max_m: 42 },
            { ...tags, 'accuracy:meters': '42' },
            undefined,
        ],
        ['in a building with an entrance (iD)', { ajout_osm: 'porte' }, undefined, undefined],
        ['already in OSM', { osm: 'presente', ajout_osm: null }, undefined, undefined],
        ['not combined', { combinee: false }, undefined, undefined],
        ['without tags', { etiquettes_osm: null }, undefined, undefined],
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
            WITH_POSTCODES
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

    test('units: no addr:flats', () => {
        const { nodes } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({ unites: '1, 2', sans_unite: true })],
            },
            WITH_POSTCODES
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
            WITH_POSTCODES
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
            others: [withTags({ 'addr:housenumber': '50A' })],
            housenumbers: '50;50A',
        },
        {
            description: 'several civic numbers, in numeric order',
            others: ['100', '6', '52'].map((housenumber) =>
                withTags({ 'addr:housenumber': housenumber })
            ),
            housenumbers: '6;50;52;100',
        },
    ])('same point, $description', ({ others, housenumbers }) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({}), ...others.map((properties) => address(properties))],
            },
            WITH_POSTCODES
        );
        expect(nodes.features.map((node) => node.properties?.['addr:housenumber'])).toEqual([
            housenumbers,
        ]);
        expect(nodes.features[0].geometry.coordinates).toEqual([-61.5, 47.6]);
        expect(skipped).toEqual(NONE_SKIPPED);
    });

    // Distinct civic numbers on the same point, with other tags: a node each, 1 m apart from west to east, centred
    // on the point
    test('same point, another street: two nodes', () => {
        const other = withTags({
            'addr:housenumber': '12',
            'addr:street': 'Chemin Secondaire',
        });
        const expected = [
            { 'addr:housenumber': '12', 'addr:street': 'Chemin Secondaire' },
            { 'addr:housenumber': '50', 'addr:street': 'Chemin Principal' },
        ];
        const point = [-61.5, 47.6];
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address(other), address({})] },
            WITH_POSTCODES
        );
        expect(nodes.features).toHaveLength(2);
        nodes.features.forEach((node, index) => {
            expect(node.properties).toMatchObject(expected[index]);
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
                        address(withTags({ 'addr:housenumber': String(1000 + index) }))
                    ),
                },
                WITH_POSTCODES
            );
            expect(nodes.features).toHaveLength(nodeCount);
            expect(skipped).toEqual({ ...NONE_SKIPPED, liste_trop_longue: skippedCount });
        }
    );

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
