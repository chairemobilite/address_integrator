import { describe, expect, test } from 'vitest';
import type { Feature, GeoJsonProperties } from 'geojson';

import { osmNodesToAdd } from '../components/osmNodesToAdd.js';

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
        villes: ['Grosse-Île'],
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

/** No address left out */
const NONE_SKIPPED = {
    sans_code_postal: 0,
    plusieurs_codes_postaux: 0,
    plusieurs_points: 0,
    point_partage: 0,
    liste_trop_longue: 0,
};

describe('osmNodesToAdd', () => {
    test.each<[string, GeoJsonProperties, Record<string, string> | undefined, string | undefined]>([
        ['to add as a node', {}, tags, undefined],
        ['civic suffix', { suffixe: 'A' }, { ...tags, 'addr:housenumber': '50A' }, undefined],
        ['units', { unites: '1, 2, 3' }, { ...tags, 'addr:unit': '1;2;3' }, undefined],
        [
            'street in sections, Canada Post name',
            {
                rue: 'Chemin Central (Havre-aux-Maisons)',
                villes: ['Les Îles-de-la-Madeleine', 'Havre-aux-Maisons'],
            },
            { ...tags, 'addr:street': 'Chemin Central', 'addr:city': 'Havre-aux-Maisons' },
            undefined,
        ],
        [
            'several Canada Post names: the municipality name',
            { villes: ['Les Îles-de-la-Madeleine', 'Bassin', 'Havre-Aubert'] },
            { ...tags, 'addr:city': 'Les Îles-de-la-Madeleine' },
            undefined,
        ],
        ['in a building with an entrance (iD)', { ajout_osm: 'porte' }, undefined, undefined],
        ['already in OSM', { osm: 'presente', ajout_osm: null }, undefined, undefined],
        ['not combined', { combinee: false }, undefined, undefined],
        ['without postal code', { code_postal: null }, undefined, 'sans_code_postal'],
        [
            'several postal codes',
            { code_postal: 'G4T 6A6, G4T 6A7' },
            undefined,
            'plusieurs_codes_postaux',
        ],
    ])('%s', (_, properties, expectedTags, skippedReason) => {
        const { nodes, skipped } = osmNodesToAdd(
            { type: 'FeatureCollection', features: [address(properties)] },
            true
        );
        expect(nodes.features.map((node) => node.properties)).toEqual(
            expectedTags ? [expectedTags] : []
        );
        expect(skipped).toEqual(
            skippedReason ? { ...NONE_SKIPPED, [skippedReason]: 1 } : NONE_SKIPPED
        );
    });

    // Two property registry units with the same address (e.g. the units of a lot): one node on the same point
    test.each<[string, number[], number, string | undefined]>([
        ['same point', [-61.5, 47.6], 1, undefined],
        ['within the tolerance', [-61.50003, 47.6], 1, undefined],
        ['distinct points', [-61.5003, 47.6], 0, 'plusieurs_points'],
    ])('two units, %s', (_, otherCoordinates, nodeCount, skippedReason) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({}), address({ id_provinc: 'other' }, otherCoordinates)],
            },
            true
        );
        expect(nodes.features).toHaveLength(nodeCount);
        expect(skipped).toEqual(
            skippedReason ? { ...NONE_SKIPPED, [skippedReason]: 1 } : NONE_SKIPPED
        );
    });

    // Distinct civic numbers on the same point: one node with their housenumbers, unless their other tags differ
    test.each([
        {
            description: 'civic number and suffix',
            others: [{ suffixe: 'A' }],
            housenumbers: ['50;50A'],
            skipped: 0,
        },
        {
            description: 'several civic numbers, in numeric order',
            others: [{ numero: 100 }, { numero: 6 }, { numero: 52 }],
            housenumbers: ['6;50;52;100'],
            skipped: 0,
        },
        {
            description: 'units of one of them',
            others: [{ suffixe: 'A', unites: '1, 2' }],
            housenumbers: [],
            skipped: 2,
        },
        {
            description: 'another street',
            others: [{ numero: 12, rue: 'Chemin Secondaire' }],
            housenumbers: [],
            skipped: 2,
        },
    ])('same point, $description', ({ others, housenumbers, skipped: count }) => {
        const { nodes, skipped } = osmNodesToAdd(
            {
                type: 'FeatureCollection',
                features: [address({}), ...others.map((properties) => address(properties))],
            },
            true
        );
        expect(nodes.features.map((node) => node.properties?.['addr:housenumber'])).toEqual(
            housenumbers
        );
        expect(nodes.features.map((node) => node.geometry.coordinates)).toEqual(
            housenumbers.map(() => [-61.5, 47.6])
        );
        expect(skipped).toEqual({ ...NONE_SKIPPED, point_partage: count });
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
                true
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
            false
        );
        expect(nodes.features.map((node) => node.properties)).toEqual([
            { ...tags, 'addr:postcode': undefined },
        ]);
        expect(skipped).toEqual(NONE_SKIPPED);
    });
});
