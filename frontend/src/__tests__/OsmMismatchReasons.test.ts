import { describe, expect, test } from 'vitest';

import { describeOsmMismatch } from '../components/OsmMismatchReasons.js';

describe('describeOsmMismatch', () => {
    test.each([
        {
            source: 'osm' as const,
            reason: {
                name: 'Chemin Boudreau',
                other_name: 'Chemin Boudreau (Cap-aux-Meules)',
                outside_meters: null,
            },
            expected:
                'Nom différent dans RQRR : « Chemin Boudreau (Cap-aux-Meules) ». Ajouter ref_name=Chemin Boudreau (Cap-aux-Meules)',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Rue De Lorimier',
                other_name: 'Rue de Lorimier',
                outside_meters: null,
            },
            expected:
                'Nom différent dans RQRR : « Rue de Lorimier ». Corriger name=Rue de Lorimier',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Avenue Prince-Albert',
                other_name: 'Avenue Prince Albert',
                outside_meters: null,
            },
            expected: 'Nom différent dans OSM : « Avenue Prince Albert »',
        },
        {
            source: 'rqrr' as const,
            reason: { name: 'Chemin du Quai', other_name: null, outside_meters: null },
            expected: 'Absente de OSM à cet endroit',
        },
        {
            source: 'osm' as const,
            reason: { name: 'Chemin du Quai', other_name: 'Chemin du Quai', outside_meters: 42.4 },
            expected:
                'Géométrie : 42 m à plus de 10 m de « Chemin du Quai » dans RQRR (rue trop longue ou mal tracée dans une des sources)',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Chemin Principal',
                other_name: 'Route 199 (Fatima)',
                outside_meters: 407,
            },
            expected:
                'Nom différent dans RQRR : « Route 199 (Fatima) ». Corriger name=Route 199 et ref_name=Route 199 (Fatima), ou garder le nom usuel avec official_name=Route 199',
        },
    ])('$source $reason.name', ({ source, reason, expected }) => {
        expect(describeOsmMismatch(reason, source)).toBe(expected);
    });
});
