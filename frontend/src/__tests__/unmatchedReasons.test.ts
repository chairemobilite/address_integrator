import { describe, expect, test } from 'vitest';

import { unmatchedDecision } from '../components/unmatchedReasons.js';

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
