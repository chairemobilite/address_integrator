import { expect, test } from 'vitest';

import type { SourceRow } from '../components/MatchedAddressAttributes.js';
import {
    civicWithSuffix,
    formatPostalCode,
    rqaPostalCodesByUnit,
    sortedSourceRows,
    sourceRowLabel,
    sourceRowSummary,
    sourcesByUnit,
} from '../components/sourceRowSummary.js';

const row = (source: SourceRow['source'], attributes: Record<string, unknown>): SourceRow => ({
    source,
    attributes: Object.entries(attributes),
    coordinates: null,
});

test.each([
    [
        'RQA with a unit',
        row('rqa', {
            unite_corrigee: '201',
            numero_municipal: 465,
            suffixe_corrige: null,
            odonyme_recompose_normal: 'Avenue du Mont-Royal Est',
        }),
        '201-465 Avenue du Mont-Royal Est',
    ],
    [
        'RQA with a suffix, without unit',
        row('rqa', {
            unite_corrigee: null,
            numero_municipal: 5,
            suffixe_corrige: 'A',
            odonyme_recompose_normal: 'Chemin Ernest',
        }),
        '5A Chemin Ernest',
    ],
    [
        'address removed from the RQA',
        row('rqa_removed', {
            numero_unite: '2',
            numero_municipal: 5,
            numero_municipal_suffixe: 'A',
            odonyme_recompose_normal: 'Chemin Ernest',
        }),
        '2-5A Chemin Ernest',
    ],
    [
        'DGEQ with a unit suffix',
        row('dgeq', {
            unit_number: '3',
            unit_number_suffix: 'B',
            civic_number: 12,
            civic_number_suffix: null,
            dgeq_odonym_street_name: 'Rue A',
        }),
        '3B-12 Rue A',
    ],
    [
        'property registry address with the combined street name',
        row('pr_address', {
            address_app_number: null,
            address_civic_number_start: 5,
            address_civic_letter_start: null,
            address_street_name: 'ERNEST',
        }),
        '5 Chemin Ernest',
    ],
    ['property registry unit', row('pr', { addresses_text: '5 CHEMIN ERNEST' }), '5 CHEMIN ERNEST'],
    ['combined street', row('combined', { corrected: 'Chemin Ernest' }), 'Chemin Ernest'],
])('%s', (_name, sourceRow, expected) => {
    expect(sourceRowSummary(sourceRow, 'Chemin Ernest')).toBe(expected);
});

test('sortedSourceRows groups by source, then sorts alphabetically with the numbers in numeric order', () => {
    const rqa = (unit: string) =>
        row('rqa', {
            unite_corrigee: unit,
            numero_municipal: 1,
            odonyme_recompose_normal: 'Rue A',
        });
    const rows = [
        rqa('10'),
        row('dgeq', { civic_number: 1, dgeq_odonym_street_name: 'Rue A' }),
        rqa('2'),
        rqa('B'),
    ];
    expect(sortedSourceRows(rows, 'Rue A').map(({ summary }) => summary)).toEqual([
        '2-1 Rue A',
        '10-1 Rue A',
        'B-1 Rue A',
        '1 Rue A',
    ]);
});

test('sourcesByUnit lists the sources of each unit, the address without unit under an empty unit', () => {
    const rows = [
        row('dgeq', { unit_number: '1', unit_number_suffix: null }),
        row('rqa', { unite_corrigee: '1' }),
        row('rqa', { unite_corrigee: null }),
        row('pr_address', { address_app_number: null }),
        row('pr', { addresses_text: '5 CHEMIN ERNEST' }),
        row('rqa_removed', { numero_unite: '2' }),
    ];
    expect(sourcesByUnit(rows)).toEqual(
        new Map([
            ['', ['PR adresse', 'RQA']],
            ['1', ['RQA', 'DGEQ']],
        ])
    );
});

test.each([
    ['without suffix', '38', '', '38'],
    ['letter', '38', 'A', '38A'],
    ['fraction', '38', '1/2', '38 1/2'],
    ['unicode fraction', '38', '½', '38½'],
    ['letter and number', '38', 'B6', '38 B6'],
])('civicWithSuffix %s', (_name, civic, suffix, expected) => {
    expect(civicWithSuffix(civic, suffix)).toBe(expected);
});

test('sourcesByUnit counts each unit of a property registry range of units', () => {
    const range = row('pr_address', {
        address_civic_number_start: 38,
        address_civic_letter_start: '1',
        address_civic_number_end: 38,
        address_civic_letter_end: '3',
    });
    expect([...sourcesByUnit([range]).keys()]).toEqual(['1', '2', '3']);
});

test.each([
    [
        'unit in the letter',
        { address_civic_number_start: 38, address_civic_letter_start: '1' },
        '1-38',
    ],
    [
        'range of units in the letters',
        {
            address_civic_number_start: 38,
            address_civic_letter_start: '1',
            address_civic_number_end: 38,
            address_civic_letter_end: '3',
        },
        '1-38 à 3-38',
    ],
    [
        'range of letters',
        {
            address_civic_number_start: 38,
            address_civic_letter_start: 'A',
            address_civic_number_end: 38,
            address_civic_letter_end: 'C',
        },
        '38A à 38C',
    ],
    [
        'range of civic numbers',
        {
            address_civic_number_start: 38,
            address_civic_letter_start: null,
            address_civic_number_end: 42,
            address_civic_letter_end: null,
        },
        '38 à 42',
    ],
    [
        'apartment number',
        {
            address_app_number: '4',
            address_civic_number_start: 38,
            address_civic_letter_start: null,
        },
        '4-38',
    ],
])('sourceRowSummary of a property registry address: %s', (_name, attributes, address) => {
    expect(sourceRowSummary(row('pr_address', attributes), 'Chemin Ernest')).toBe(
        `${address} Chemin Ernest`
    );
});

test.each([
    ['without space', 'G4T6E1', 'G4T 6E1'],
    ['with a space', 'G4T 6E1', 'G4T 6E1'],
    ['in lowercase', 'g4t6e1', 'G4T 6E1'],
    ['not 6 characters', 'G4T6E', 'G4T6E'],
])('formatPostalCode %s', (_name, postalCode, expected) => {
    expect(formatPostalCode(postalCode)).toBe(expected);
});

test('rqaPostalCodesByUnit gives the RQA postal code of each unit', () => {
    const rqa = (unit: string | null, postalCode: string | null) =>
        row('rqa', { unite_corrigee: unit, code_postal: postalCode });
    const rows = [
        rqa(null, 'G4T6E1'),
        rqa('1', 'G4T6E2'),
        rqa('3', null),
        row('dgeq', { code_postal: 'H0H0H0' }),
    ];
    expect([...rqaPostalCodesByUnit(rows)]).toEqual([
        ['', 'G4T 6E1'],
        ['1', 'G4T 6E2'],
    ]);
});

test.each([
    {
        description: 'property registry unit of the address',
        source: 'pr' as const,
        idProvinc: '1',
        expected: 'PR point',
    },
    {
        description: 'property registry unit of the matricule of a RQA address',
        source: 'pr' as const,
        idProvinc: null,
        expected: 'PR point du matricule RQA',
    },
    {
        description: 'property registry address of the matricule of a RQA address',
        source: 'pr_address' as const,
        idProvinc: undefined,
        expected: 'PR adresse du matricule RQA',
    },
    {
        description: 'RQA address without property registry unit',
        source: 'rqa' as const,
        idProvinc: null,
        expected: 'RQA',
    },
])('sourceRowLabel: $description', ({ source, idProvinc, expected }) => {
    expect(sourceRowLabel(row(source, {}), idProvinc)).toBe(expected);
});
