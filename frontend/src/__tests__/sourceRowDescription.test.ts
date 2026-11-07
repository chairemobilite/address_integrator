import { describe, expect, test } from 'vitest';

import { sourceRowDescription } from '../components/sourceRowDescription.js';
import type { SourceRow } from '../components/MatchedAddressAttributes.js';

/** Row of a source with these attributes */
const row = (source: SourceRow['source'], attributes: [string, unknown][]): SourceRow => ({
    source,
    attributes,
    coordinates: null,
});

describe('sourceRowDescription', () => {
    test.each([
        ['RQA category', row('rqa', [['categorie', 'SERV']]), 'Service (SERV)'],
        [
            'RQA without correspondence',
            row('rqa', [['categorie', 'SACO']]),
            'Sans correspondance au rôle d’évaluation (SACO)',
        ],
        ['RQA unknown category', row('rqa', [['categorie', 'ABCD']]), 'ABCD'],
        ['RQA without category', row('rqa', [['categorie', null]]), ''],
        [
            'property registry use',
            row('pr', [
                ['code_utilisation', '1000'],
                ['code_utilisation_description', 'Logement'],
            ]),
            'Logement (1000)',
        ],
        ['property registry without use', row('pr', [['code_utilisation', null]]), ''],
        ['other source', row('dgeq', [['categorie', 'SERV']]), ''],
    ])('%s', (_, sourceRow, expected) => {
        expect(sourceRowDescription(sourceRow)).toBe(expected);
    });
});
