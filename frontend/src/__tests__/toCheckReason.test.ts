import { describe, expect, test } from 'vitest';

import {
    missingSourcesNote,
    missingSourcesReason,
    toCheckReason,
} from '../components/toCheckReason.js';

const street = (normalized: string, name: string, sources: string[]) => ({
    normalized,
    name,
    sources,
});

describe('toCheckReason', () => {
    test.each([
        {
            description: 'name without discriminator in Odonymie Québec',
            others: [street('chemin de gros-cap', 'Chemin de Gros-Cap', ['QO'])],
            expected:
                '« Chemin de Gros-Cap » sans discriminant dans QO: confirmer si c’est la même rue',
        },
        {
            description: 'name without discriminator in a near OSM street',
            others: [street('chemin de gros-cap', 'Chemin de Gros-Cap', ['QO', 'OSM'])],
            isNearOsmWithoutDiscriminator: true,
            expected:
                '« Chemin de Gros-Cap » sans discriminant dans QO, OSM (voie OSM proche sans official_name ou nom usuel conservé): ajouter l’official_name dans OSM, ou confirmer si c’est la même rue',
        },
        {
            description: 'name without discriminator in an OSM street elsewhere: OSM not named',
            others: [street('chemin de gros-cap', 'Chemin de Gros-Cap', ['QO', 'OSM'])],
            expected:
                '« Chemin de Gros-Cap » sans discriminant dans QO: confirmer si c’est la même rue',
        },
        {
            description: 'name without discriminator only in an OSM street elsewhere',
            others: [street('chemin de gros-cap', 'Chemin de Gros-Cap', ['OSM'])],
            expected: 'Rue RQRR en plusieurs parties: confirmer ou scinder',
        },
        {
            description: 'street in several parts',
            others: [street('chemin du quai', 'Chemin du Quai', ['QO'])],
            expected: 'Rue RQRR en plusieurs parties: confirmer ou scinder',
        },
    ])('$description', ({ others, expected, isNearOsmWithoutDiscriminator = false }) => {
        const toCheck = street(
            'chemin de gros-cap (cap-aux-meules)',
            'Chemin de Gros-Cap (Cap-aux-Meules)',
            ['PR', 'RQRR']
        );
        expect(toCheckReason(toCheck, others, isNearOsmWithoutDiscriminator)).toBe(expected);
    });
});

describe('missingSourcesReason', () => {
    test.each([
        {
            sources: ['QO', 'OSM', 'DGEQ', 'RQRR'],
            expected:
                'Absente de PR: confirmer si la rue existe, sinon signaler ses tronçons au MTMD',
        },
        { sources: ['QO'], expected: 'Absente de RQRR, PR, OSM: pas de tronçon RQRR à combiner' },
    ])('$sources', ({ sources, expected }) => {
        expect(missingSourcesReason(street('rue', 'Rue', sources))).toBe(expected);
    });
});

describe('missingSourcesNote', () => {
    test.each([
        { sources: ['QO', 'OSM', 'RQA', 'RQRR'], expected: 'Absente des sources suivantes: PR' },
        { sources: ['PR'], expected: 'Absente des sources suivantes: RQRR, OSM' },
    ])('$sources', ({ sources, expected }) => {
        expect(missingSourcesNote({ sources })).toBe(expected);
    });
});
