import { describe, expect, test } from 'vitest';

import { combinedStreetSources, type CombinedStreet } from '../components/combinedStreetModels.js';

const street = (flags: Partial<CombinedStreet>): CombinedStreet => ({
    id: 1,
    normalized: 'rue des pins',
    corrected: 'Rue des Pins',
    rqrr_name: 'Rue des Pins',
    is_in_rqrr: false,
    is_in_pr: false,
    is_in_osm: false,
    is_in_qo: false,
    is_in_dgeq: false,
    is_ignored: false,
    confirmed: true,
    split_from: null,
    manual_actions: [],
    language: 'fr',
    ...flags,
});

describe('combinedStreetSources', () => {
    test.each([
        { flags: {}, expected: [] },
        {
            flags: { is_in_rqrr: true, is_in_pr: true, is_in_osm: true },
            expected: ['RQRR', 'PR', 'OSM'],
        },
        {
            flags: {
                is_in_dgeq: true,
                is_in_qo: true,
                is_in_rqrr: true,
                is_in_pr: true,
                is_in_osm: true,
            },
            expected: ['RQRR', 'PR', 'OSM', 'QO', 'DGEQ'],
        },
    ])('$expected', ({ flags, expected }) => {
        expect(combinedStreetSources(street(flags))).toEqual(expected);
    });
});
