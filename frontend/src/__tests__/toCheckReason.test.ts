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
                '« Chemin de Gros-Cap » sans discriminant dans QO : confirmer si c’est la même rue',
        },
        {
            description: 'name without discriminator in OSM',
            others: [street('chemin de gros-cap', 'Chemin de Gros-Cap', ['OSM'])],
            expected:
                '« Chemin de Gros-Cap » sans discriminant dans OSM (voie OSM sans official_name ou nom usuel conservé) : confirmer si c’est la même rue',
        },
        {
            description: 'street in several parts',
            others: [street('chemin du quai', 'Chemin du Quai', ['QO'])],
            expected: 'Rue RQRR en plusieurs parties : confirmer ou scinder',
        },
    ])('$description', ({ others, expected }) => {
        const toCheck = street(
            'chemin de gros-cap (cap-aux-meules)',
            'Chemin de Gros-Cap (Cap-aux-Meules)',
            ['PR', 'RQRR']
        );
        expect(toCheckReason(toCheck, others)).toBe(expected);
    });
});

describe('missingSourcesReason', () => {
    test.each([
        {
            sources: ['QO', 'OSM', 'DGEQ', 'RQRR'],
            expected:
                'Absente de PR : confirmer si la rue existe, sinon signaler ses tronçons au MTMD',
        },
        { sources: ['QO'], expected: 'Absente de RQRR, PR, OSM : pas de tronçon RQRR à combiner' },
    ])('$sources', ({ sources, expected }) => {
        expect(missingSourcesReason(street('rue', 'Rue', sources))).toBe(expected);
    });
});

describe('missingSourcesNote', () => {
    test.each([
        { sources: ['QO', 'OSM', 'RQA', 'RQRR'], expected: 'Absente des sources suivantes : PR' },
        { sources: ['PR'], expected: 'Absente des sources suivantes : RQRR, OSM' },
    ])('$sources', ({ sources, expected }) => {
        expect(missingSourcesNote({ sources })).toBe(expected);
    });
});
