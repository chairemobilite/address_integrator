import { describe, expect, test } from 'vitest';

import {
    describeOsmMismatch,
    missingDiscriminatorFix,
    officialNameToCopy,
    streetsToAttach,
    type OsmMismatchReason,
} from '../components/OsmMismatchReasons.js';

describe('describeOsmMismatch', () => {
    test.each([
        {
            source: 'osm' as const,
            reason: {
                kind: 'osm_missing_discriminator' as const,
                name: 'Chemin Boudreau',
                other_name: 'Chemin Boudreau (Cap-aux-Meules)',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
            },
            expected:
                'Nom différent: OSM « Chemin Boudreau », RQRR « Chemin Boudreau (Cap-aux-Meules) »',
        },
        {
            source: 'osm' as const,
            reason: {
                kind: 'different_name' as const,
                name: 'Rue De Lorimier',
                other_name: 'Rue de Lorimier',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
            },
            expected:
                'Nom différent: OSM « Rue De Lorimier », RQRR « Rue de Lorimier ». Corriger name=Rue de Lorimier',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'different_name' as const,
                name: 'Avenue Prince-Albert',
                other_name: 'Avenue Prince Albert',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
            },
            expected: 'Nom différent: RQRR « Avenue Prince-Albert », OSM « Avenue Prince Albert »',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'missing' as const,
                name: 'Chemin du Quai',
                other_name: null,
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                street: null,
                other_street: null,
            },
            expected: 'Absente de OSM à cet endroit',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'other_geometry' as const,
                name: 'Chemin du Quai',
                other_name: 'Chemin du Quai',
                outside_meters: 0,
                other_outside_meters: 42.4,
                qo_streets: [],
                municipality_code: 65005,
                street: null,
                other_street: null,
            },
            expected:
                'Géométrie: « Chemin du Quai » dans OSM a 42 m à plus de 20 m de ce tracé (une des deux sources est à corriger)',
        },
        {
            source: 'osm' as const,
            reason: {
                kind: 'geometry' as const,
                name: 'Chemin du Quai',
                other_name: 'Chemin du Quai',
                outside_meters: 42.4,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                street: null,
                other_street: null,
            },
            expected:
                'Géométrie: 42 m à plus de 20 m de « Chemin du Quai » dans RQRR (rue trop longue ou mal tracée dans une des sources)',
        },
        {
            source: 'osm' as const,
            reason: {
                kind: 'different_name' as const,
                name: 'Chemin Principal',
                other_name: 'Route 199 (Fatima)',
                outside_meters: 407,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
            },
            expected:
                'Nom différent: OSM « Chemin Principal », RQRR « Route 199 (Fatima) ». Corriger name=Route 199 et official_name=Route 199 (Fatima), ou garder le nom usuel avec official_name=Route 199 (Fatima)',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'different_name' as const,
                name: 'Rue les Érables',
                other_name: 'Boulevard Sainte-Rose (Laval-Ouest)',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                other_is_official_name: true,
            },
            expected:
                'Nom différent: RQRR « Rue les Érables », OSM official_name « Boulevard Sainte-Rose (Laval-Ouest) »',
        },
        {
            source: 'osm' as const,
            reason: {
                kind: 'different_name' as const,
                name: 'Boulevard Sainte-Rose (Laval-Ouest)',
                other_name: 'Rue les Érables',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                is_official_name: true,
            },
            expected:
                'Nom différent: OSM official_name « Boulevard Sainte-Rose (Laval-Ouest) », RQRR « Rue les Érables ». Corriger official_name=Rue les Érables, ou le retirer si name est déjà ce nom',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'place_missing' as const,
                name: 'Île Morton',
                other_name: null,
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                is_place: true,
            },
            expected: 'Lieu absent de OSM: aucun lieu « Île Morton » (île, lac…) à cet endroit',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'osm_missing_discriminator' as const,
                name: 'Boulevard des Laurentides (Auteuil)',
                other_name: 'Boulevard des Laurentides',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                osm_official_names_disagree: true,
            },
            expected:
                'Nom différent: RQRR « Boulevard des Laurentides (Auteuil) », OSM « Boulevard des Laurentides ». Les tags official_name, official_name:left et official_name:right de la voie OSM ne concordent pas et sont ignorés: official_name doit être « gauche;droite », dans le sens de la voie',
        },
        {
            source: 'rqrr' as const,
            reason: {
                kind: 'place_name' as const,
                name: 'Île Morton',
                other_name: 'Île Rathé',
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                municipality_code: 65005,
                is_place: true,
            },
            expected: 'Nom de lieu différent: RQRR « Île Morton », OSM « Île Rathé »',
        },
    ])('$source $reason.name', ({ source, reason, expected }) => {
        expect(
            describeOsmMismatch(
                {
                    is_official_name: false,
                    other_is_official_name: false,
                    is_place: false,
                    osm_official_names_disagree: false,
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
    const reason = (kind: OsmMismatchReason['kind'], name: string, other_name: string) => ({
        kind,
        name,
        other_name,
        is_official_name: false,
        other_is_official_name: false,
        is_place: false,
        outside_meters: null,
        other_outside_meters: null,
        qo_streets: [],
        osm_official_names_disagree: false,
        municipality_code: 65005,
        street: null,
        other_street: null,
    });
    test.each([
        {
            kind: 'osm_missing_discriminator' as const,
            source: 'osm' as const,
            name: 'Chemin Boudreau',
            other: 'Chemin Boudreau (Cap-aux-Meules)',
            expected:
                'Inscrire « Chemin Boudreau (Cap-aux-Meules) » dans le tag official_name dans OSM pour corriger.',
        },
        {
            kind: 'osm_missing_discriminator' as const,
            source: 'rqrr' as const,
            name: 'Chemin Boudreau (Cap-aux-Meules)',
            other: 'Chemin Boudreau',
            expected:
                'Inscrire « Chemin Boudreau (Cap-aux-Meules) » dans le tag official_name dans OSM pour corriger.',
        },
        {
            kind: 'different_name' as const,
            source: 'osm' as const,
            name: 'Chemin Principal',
            other: 'Route 199 (Fatima)',
            expected: null,
        },
        {
            kind: 'different_name' as const,
            source: 'osm' as const,
            name: 'Rue De Lorimier',
            other: 'Rue de Lorimier',
            expected: null,
        },
    ])('$source $name', ({ kind, source, name, other, expected }) => {
        expect(missingDiscriminatorFix(reason(kind, name, other), source)).toBe(expected);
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
            kind: 'different_name' as const,
            name,
            other_name: otherName,
            is_official_name: false,
            other_is_official_name: false,
            is_place: isPlace,
            outside_meters: null,
            other_outside_meters: null,
            qo_streets: [],
            osm_official_names_disagree: false,
            municipality_code: 65005,
            street: null,
            other_street: null,
        };
        expect(officialNameToCopy(reason, source)).toBe(expected);
    });
});

describe('streetsToAttach', () => {
    const parsed = (original: string, normalized: string, discriminator: string | null) => ({
        original,
        normalized,
        generic: null,
        determinant: null,
        specific: null,
        number: null,
        number_suffix: null,
        orientation: null,
        discriminator,
    });
    const fabreville = parsed(
        'Boulevard Dagenais Ouest (Fabreville)',
        'boulevard dagenais ouest (fabreville)',
        'Fabreville'
    );
    const vimont = parsed(
        'Boulevard Dagenais Ouest (Vimont)',
        'boulevard dagenais ouest (vimont)',
        'Vimont'
    );
    const withoutDiscriminator = parsed(
        'Boulevard Dagenais Ouest',
        'boulevard dagenais ouest',
        null
    );
    test.each([
        {
            description: 'OSM official_name with another discriminator',
            expected: { rqrrStreet: fabreville, osmStreet: vimont },
        },
        {
            description: 'RQRR name without discriminator',
            rqrrStreet: withoutDiscriminator,
            expected: { rqrrStreet: withoutDiscriminator, osmStreet: vimont },
        },
        {
            description: 'OSM street selected',
            source: 'osm' as const,
            expected: { rqrrStreet: fabreville, osmStreet: vimont },
        },
        {
            description: 'OSM name not from official_name',
            osmIsOfficialName: false,
            expected: null,
        },
        {
            description: 'OSM street selected, name not from official_name',
            source: 'osm' as const,
            osmIsOfficialName: false,
            expected: null,
        },
        {
            description: 'OSM official_name without discriminator',
            osmStreet: withoutDiscriminator,
            expected: null,
        },
        {
            description: 'another street name',
            osmStreet: parsed('Rue Vimont (Vimont)', 'rue vimont (vimont)', 'Vimont'),
            expected: null,
        },
        {
            description: 'no OSM street nearby',
            osmStreet: null,
            expected: null,
        },
        {
            description: 'OSM street selected, no RQRR street nearby',
            source: 'osm' as const,
            rqrrStreet: null,
            expected: null,
        },
        {
            description: 'another kind of difference',
            kind: 'geometry' as const,
            expected: null,
        },
    ])(
        '$description',
        ({
            source = 'rqrr' as const,
            rqrrStreet = fabreville,
            osmStreet = vimont,
            osmIsOfficialName = true,
            kind = 'different_name' as const,
            expected,
        }) => {
            const [street, otherStreet] =
                source === 'rqrr' ? [rqrrStreet, osmStreet] : [osmStreet, rqrrStreet];
            const reason = {
                kind,
                name: street?.original ?? '',
                other_name: otherStreet?.original ?? null,
                is_official_name: source === 'osm' && osmIsOfficialName,
                other_is_official_name: source === 'rqrr' && osmIsOfficialName,
                is_place: false,
                outside_meters: null,
                other_outside_meters: null,
                qo_streets: [],
                osm_official_names_disagree: false,
                municipality_code: 65005,
                street,
                other_street: otherStreet,
            };
            expect(streetsToAttach(reason, source)).toEqual(expected);
        }
    );
});
