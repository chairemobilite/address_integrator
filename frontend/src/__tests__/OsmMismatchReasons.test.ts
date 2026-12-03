import { describe, expect, test } from 'vitest';

import {
    describeOsmMismatch,
    missingDiscriminatorFix,
    officialNameToCopy,
} from '../components/OsmMismatchReasons.js';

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
                'Nom différent : OSM « Chemin Boudreau », RQRR « Chemin Boudreau (Cap-aux-Meules) »',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Rue De Lorimier',
                other_name: 'Rue de Lorimier',
                outside_meters: null,
            },
            expected:
                'Nom différent : OSM « Rue De Lorimier », RQRR « Rue de Lorimier ». Corriger name=Rue de Lorimier',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Avenue Prince-Albert',
                other_name: 'Avenue Prince Albert',
                outside_meters: null,
            },
            expected: 'Nom différent : RQRR « Avenue Prince-Albert », OSM « Avenue Prince Albert »',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Chemin du Quai',
                other_name: null,
                outside_meters: null,
                street: null,
                other_street: null,
            },
            expected: 'Absente de OSM à cet endroit',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Chemin du Quai',
                other_name: 'Chemin du Quai',
                outside_meters: 42.4,
                street: null,
                other_street: null,
            },
            expected:
                'Géométrie : 42 m à plus de 20 m de « Chemin du Quai » dans RQRR (rue trop longue ou mal tracée dans une des sources)',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Chemin Principal',
                other_name: 'Route 199 (Fatima)',
                outside_meters: 407,
            },
            expected:
                'Nom différent : OSM « Chemin Principal », RQRR « Route 199 (Fatima) ». Corriger name=Route 199 et official_name=Route 199 (Fatima), ou garder le nom usuel avec official_name=Route 199 (Fatima)',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Rue les Érables',
                other_name: 'Boulevard Sainte-Rose (Laval-Ouest)',
                outside_meters: null,
                other_is_official_name: true,
            },
            expected:
                'Nom différent : RQRR « Rue les Érables », OSM official_name « Boulevard Sainte-Rose (Laval-Ouest) »',
        },
        {
            source: 'osm' as const,
            reason: {
                name: 'Boulevard Sainte-Rose (Laval-Ouest)',
                other_name: 'Rue les Érables',
                outside_meters: null,
                is_official_name: true,
            },
            expected:
                'Nom différent : OSM official_name « Boulevard Sainte-Rose (Laval-Ouest) », RQRR « Rue les Érables ». Corriger official_name=Rue les Érables, ou le retirer si name est déjà ce nom',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Île Morton',
                other_name: null,
                outside_meters: null,
                is_place: true,
            },
            expected: 'Lieu absent de OSM : aucun lieu « Île Morton » (île, lac…) à cet endroit',
        },
        {
            source: 'rqrr' as const,
            reason: {
                name: 'Île Morton',
                other_name: 'Île Rathé',
                outside_meters: null,
                is_place: true,
            },
            expected: 'Nom de lieu différent : RQRR « Île Morton », OSM « Île Rathé »',
        },
    ])('$source $reason.name', ({ source, reason, expected }) => {
        expect(
            describeOsmMismatch(
                {
                    is_official_name: false,
                    other_is_official_name: false,
                    is_place: false,
                    ...reason,
                    street: null,
                    other_street: null,
                },
                source
            )
        ).toBe(expected);
    });
});

describe('missingDiscriminatorFix', () => {
    const reason = (name: string, other_name: string) => ({
        name,
        other_name,
        is_official_name: false,
        other_is_official_name: false,
        is_place: false,
        outside_meters: null,
        street: null,
        other_street: null,
    });
    test.each([
        {
            source: 'osm' as const,
            name: 'Chemin Boudreau',
            other: 'Chemin Boudreau (Cap-aux-Meules)',
            expected:
                'Inscrire « Chemin Boudreau (Cap-aux-Meules) » dans le tag official_name dans OSM pour corriger.',
        },
        {
            source: 'rqrr' as const,
            name: 'Chemin Boudreau (Cap-aux-Meules)',
            other: 'Chemin Boudreau',
            expected:
                'Inscrire « Chemin Boudreau (Cap-aux-Meules) » dans le tag official_name dans OSM pour corriger.',
        },
        {
            source: 'osm' as const,
            name: 'Chemin Principal',
            other: 'Route 199 (Fatima)',
            expected: null,
        },
        {
            source: 'osm' as const,
            name: 'Rue De Lorimier',
            other: 'Rue de Lorimier',
            expected: null,
        },
    ])('$source $name', ({ source, name, other, expected }) => {
        expect(missingDiscriminatorFix(reason(name, other), source)).toBe(expected);
    });
});

describe('officialNameToCopy', () => {
    test.each([
        {
            description: 'RQRR street with a discriminator',
            source: 'rqrr' as const,
            name: 'Boulevard Dagenais Ouest (Laval-Ouest)',
            otherName: 'Boulevard Dagenais Ouest',
            isPlace: false,
            expected: 'Boulevard Dagenais Ouest (Laval-Ouest)',
        },
        {
            description: 'OSM street: the RQRR name is the other one',
            source: 'osm' as const,
            name: 'Boulevard Dagenais Ouest',
            otherName: 'Boulevard Dagenais Ouest (Laval-Ouest)',
            isPlace: false,
            expected: 'Boulevard Dagenais Ouest (Laval-Ouest)',
        },
        {
            description: 'RQRR name without discriminator',
            source: 'rqrr' as const,
            name: 'Rue de Lorimier',
            otherName: 'Rue De Lorimier',
            isPlace: false,
            expected: null,
        },
        {
            description: 'OSM street without RQRR street nearby',
            source: 'osm' as const,
            name: 'Rue A',
            otherName: null,
            isPlace: false,
            expected: null,
        },
        {
            description: 'place',
            source: 'rqrr' as const,
            name: 'Île Morton (Secteur)',
            otherName: null,
            isPlace: true,
            expected: null,
        },
    ])('$description', ({ source, name, otherName, isPlace, expected }) => {
        const reason = {
            name,
            other_name: otherName,
            is_official_name: false,
            other_is_official_name: false,
            is_place: isPlace,
            outside_meters: null,
            street: null,
            other_street: null,
        };
        expect(officialNameToCopy(reason, source)).toBe(expected);
    });
});
