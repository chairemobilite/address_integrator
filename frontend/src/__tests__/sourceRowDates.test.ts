import { describe, expect, test } from 'vitest';

import { sourceRowDates } from '../components/sourceRowDates.js';
import type { SourceRow } from '../components/MatchedAddressAttributes.js';

/** Row of a source with these attributes */
const row = (source: SourceRow['source'], attributes: [string, unknown][]): SourceRow => ({
    source,
    attributes,
    coordinates: null,
});

describe('sourceRowDates', () => {
    test.each([
        {
            description: 'property registry unit with a building',
            sourceRow: row('pr', [
                ['date_entree', 2014],
                ['building_start_date', 1957],
            ]),
            expected: 'entrée 2014 · construit 1957',
        },
        {
            description: 'property registry unit without building',
            sourceRow: row('pr', [
                ['date_entree', 2014],
                ['building_start_date', null],
            ]),
            expected: 'entrée 2014 · sans année de construction',
        },
        {
            description: 'property registry unit without year of entry',
            sourceRow: row('pr', [
                ['date_entree', null],
                ['building_start_date', 1957],
            ]),
            expected: 'construit 1957',
        },
        {
            description: 'RQA address created and modified',
            sourceRow: row('rqa', [
                ['date_creation', '2016-09-02T18:43:38-04:00'],
                ['date_modification', '2023-05-01T10:31:13-04:00'],
                ['created_at', '2026-10-01T10:00:00-04:00'],
            ]),
            expected: 'créée 2016-09-02 · modifiée 2023-05-01',
        },
        {
            description: 'RQA address without modification',
            sourceRow: row('rqa', [
                ['date_creation', '2016-09-02T18:43:38-04:00'],
                ['date_modification', null],
            ]),
            expected: 'créée 2016-09-02',
        },
        {
            description: 'RQA address without date',
            sourceRow: row('rqa', [['date_creation', null]]),
            expected: '',
        },
        {
            description: 'DGEQ address',
            sourceRow: row('dgeq', [['last_update', '2005-10-22']]),
            expected: 'mise à jour 2005-10-22',
        },
        {
            description: 'DGEQ address without date',
            sourceRow: row('dgeq', []),
            expected: '',
        },
        {
            description: 'other source',
            sourceRow: row('osm', [['date_creation', '2016-09-02T18:43:38-04:00']]),
            expected: '',
        },
    ])('$description', ({ sourceRow, expected }) => {
        expect(sourceRowDates(sourceRow)).toBe(expected);
    });
});
