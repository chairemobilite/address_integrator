import { describe, expect, test } from 'vitest';

import { revalidationText, unmatchedDecision } from '../components/unmatchedReasons.js';

describe('unmatchedDecision', () => {
    test.each([
        { description: 'no properties', properties: null, expected: null },
        {
            description: 'no decision',
            properties: { decision: null, signalee: false },
            expected: null,
        },
        {
            description: 'ignored',
            properties: { decision: 'ignore', signalee: false },
            expected: 'ignore',
        },
        { description: 'postponed', properties: { decision: 'postpone' }, expected: 'postpone' },
        {
            description: 'reported to the RQA only',
            properties: { decision: null, signalee: true },
            expected: 'report',
        },
        {
            description: 'reported to the MAMH only',
            properties: { decision: null, signalee: false, signalee_mamh: true },
            expected: 'report',
        },
        {
            description: 'reported with another decision',
            properties: { decision: 'ignore', signalee: true },
            expected: 'ignore',
        },
    ])('$description', ({ properties, expected }) => {
        expect(unmatchedDecision(properties)).toEqual(expected);
    });
});

describe('revalidationText', () => {
    test.each([
        {
            description: 'postponed address',
            changedSources: null,
            expected: 'Reportée, à revalider: la source a changé depuis, ou un an a passé',
        },
        {
            description: 'ignored address, one source changed',
            changedSources: ['pr'],
            expected: 'Ignorée, à revalider: rôle foncier modifié depuis',
        },
        {
            description: 'ignored address, several sources changed',
            changedSources: ['rqa', 'dgeq', 'osm'],
            expected: 'Ignorée, à revalider: RQA, DGEQ, OSM modifié depuis',
        },
        {
            description: 'ignored address, unknown source',
            changedSources: ['other'],
            expected: 'Ignorée, à revalider: other modifié depuis',
        },
    ])('$description', ({ changedSources, expected }) => {
        expect(revalidationText(changedSources)).toEqual(expected);
    });
});
