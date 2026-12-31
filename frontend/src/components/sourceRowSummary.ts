import i18n from '../i18n.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/** Sources of the rows, in the order of the source groups */
const SOURCE_ORDER: readonly SourceRow['source'][] = [
    'combined',
    'pr',
    'pr_address',
    'rqa',
    'rqa_removed',
    'dgeq',
    'osm',
];

/**
 * Abbreviation of the source of a row, shown next to its summary like the sources of the street names
 * @param source Source of the row
 */
const sourceAbbreviation = (source: SourceRow['source']): string =>
    i18n.t(`sourceRowSummary.abbreviations.${source}`);

/**
 * Label of the source of a row, shown next to its summary: its abbreviation, the property registry rows of an address
 * without property registry unit being those of the unit of the matricule of its RQA address, not a source of the
 * address (e.g. the unit of another address, whose lot has the address too)
 * @param row Row of a source of the address
 * @param idProvinc Property registry unit of the address, none for a RQA address without property registry address
 */
export const sourceRowLabel = (row: SourceRow, idProvinc: string | null | undefined): string =>
    !idProvinc && (row.source === 'pr' || row.source === 'pr_address')
        ? i18n.t('sourceRowSummary.ofRqaMatricule', { source: sourceAbbreviation(row.source) })
        : sourceAbbreviation(row.source);

/** Columns of the unit (number and suffix), civic number, civic suffix and street name of the address rows */
const ADDRESS_COLUMNS: Partial<
    Record<SourceRow['source'], { unit: string[]; civic: string; suffix?: string; street?: string }>
> = {
    // Units corrected by the backend, some being in the civic suffix (see `corrected_units` in rust/backend)
    rqa: {
        unit: ['unite_corrigee'],
        civic: 'numero_municipal',
        suffix: 'suffixe_corrige',
        street: 'odonyme_recompose_normal',
    },
    rqa_removed: {
        unit: ['numero_unite'],
        civic: 'numero_municipal',
        suffix: 'numero_municipal_suffixe',
        street: 'odonyme_recompose_normal',
    },
    dgeq: {
        unit: ['unit_number', 'unit_number_suffix'],
        civic: 'civic_number',
        suffix: 'civic_number_suffix',
        street: 'dgeq_odonym_street_name',
    },
    // The OSM housenumber has its suffix
    osm: { unit: ['unit'], civic: 'housenumber', street: 'street' },
};

/**
 * Civic number with its suffix: a letter or ½ right after the number (38A, 38½), another suffix after a space (38 1/2,
 * 38 B6). Same rule as `civic_with_suffix_sql` in rust/backend.
 * @param civic Civic number
 * @param suffix Civic suffix, empty when none
 */
export const civicWithSuffix = (civic: string, suffix: string): string =>
    !suffix || /^([A-Za-z]|½)$/.test(suffix) ? `${civic}${suffix}` : `${civic} ${suffix}`;

/**
 * Value of a column of a row, as text
 * @param row Row of a source of an address
 * @param column Column name
 * @returns The value, empty when null or missing
 */
export const rowValue = (row: SourceRow, column: string): string => {
    const found = row.attributes.find(([key]) => key === column)?.[1];
    return found === null || found === undefined ? '' : String(found);
};

/** Whether a property registry civic letter is a number, i.e. a unit (1-38 for 38 and 1) */
const isNumericLetter = (letter: string): boolean => /^[0-9]+$/.test(letter);

/**
 * Units of a property registry address row: its apartment number, else its numeric civic letters, every unit of
 * a range of numeric letters on the same civic number (38-1 - 38-3 is units 1 to 3 of 38)
 * @param row Property registry address row
 * @returns The units, an empty unit when none
 */
const prAddressUnits = (row: SourceRow): string[] => {
    const value = (column: string) => rowValue(row, column);
    const [start, end] = [value('address_civic_letter_start'), value('address_civic_letter_end')];
    if (value('address_app_number') || !isNumericLetter(start)) {
        return [value('address_app_number')];
    }
    const sameCivic = [value('address_civic_number_start'), ''].includes(
        value('address_civic_number_end')
    );
    if (!sameCivic || !isNumericLetter(end)) {
        return [start];
    }
    return Array.from({ length: Math.max(Number(end) - Number(start) + 1, 1) }, (_, i) =>
        String(Number(start) + i)
    );
};

/**
 * Summary of a property registry address row: its units (see `prAddressUnits`), civic number and letter (not
 * numeric), on the combined street (its street names are without generic), e.g. `1-38 à 3-38 Chemin Park`
 * @param row Property registry address row
 * @param street Combined street name
 */
const prAddressSummary = (row: SourceRow, street: string): string => {
    const value = (column: string) => rowValue(row, column);
    const address = (civic: string, letter: string, unit: string) =>
        `${unit ? `${unit}-` : ''}${civicWithSuffix(civic, isNumericLetter(letter) ? '' : letter)}`;
    const civic = value('address_civic_number_start');
    const units = prAddressUnits(row);
    const start = address(civic, value('address_civic_letter_start'), units[0]);
    const end =
        units.length > 1
            ? address(civic, '', units[units.length - 1])
            : address(
                  value('address_civic_number_end') || civic,
                  value('address_civic_letter_end'),
                  ''
              );
    // An end without number nor letter, or equal to the start, is not a range
    const isRange = value('address_civic_number_end') || value('address_civic_letter_end');
    const addresses =
        isRange && end !== start ? i18n.t('sourceRowSummary.range', { start, end }) : start;
    return `${addresses} ${street}`;
};

/**
 * Units of an address row (with their suffix), an empty unit when none
 * @param row Row of a source of the address
 * @returns The units, undefined for a row which is not an address (combined street, property registry unit)
 */
const sourceRowUnits = (row: SourceRow): string[] | undefined =>
    row.source === 'pr_address'
        ? prAddressUnits(row)
        : ADDRESS_COLUMNS[row.source] && [
              ADDRESS_COLUMNS[row.source]!.unit.map((column) => rowValue(row, column)).join(''),
          ];

/**
 * Summary of a row of a source of an address: the full address (`[unit]-[civic][suffix] [street]`) of an address
 * row, the addresses of a property registry unit, the name of the combined street
 * @param row Row of a source of the address
 * @param street Combined street name, used when the row has no full street name
 * @returns The summary, empty when the row has none of its columns
 */
export const sourceRowSummary = (row: SourceRow, street: string): string => {
    const value = (column: string) => rowValue(row, column);
    if (row.source === 'combined') {
        return value('corrected');
    }
    if (row.source === 'pr') {
        return value('addresses_text');
    }
    if (row.source === 'pr_address') {
        return prAddressSummary(row, street);
    }
    const columns = ADDRESS_COLUMNS[row.source];
    if (!columns) {
        return '';
    }
    const unit = sourceRowUnits(row)?.[0];
    const civic = `${unit ? `${unit}-` : ''}${civicWithSuffix(value(columns.civic), columns.suffix ? value(columns.suffix) : '')}`;
    return `${civic} ${(columns.street && value(columns.street)) || street}`;
};

/**
 * Rows grouped by source (in the order of `SOURCE_ORDER`) with their summaries, in alphabetical order
 * of the summaries in each source, the numbers in numeric order (2 before 10)
 * @param rows Rows of the sources of an address
 * @param street Combined street name (see `sourceRowSummary`)
 */
export const sortedSourceRows = (
    rows: SourceRow[],
    street: string
): { row: SourceRow; summary: string }[] =>
    rows
        .map((row) => ({ row, summary: sourceRowSummary(row, street) }))
        .sort(
            (a, b) =>
                SOURCE_ORDER.indexOf(a.row.source) - SOURCE_ORDER.indexOf(b.row.source) ||
                a.summary.localeCompare(b.summary, 'fr', { numeric: true })
        );

/**
 * Abbreviations of the sources having each unit of an address, in the order of `SOURCE_ORDER`. The RQA no longer has
 * the units of its removed addresses.
 * @param rows Rows of the sources of the address
 * @returns The abbreviations by unit, the address without unit under an empty unit
 */
export const sourcesByUnit = (rows: SourceRow[]): Map<string, string[]> => {
    const sources = new Map<string, string[]>();
    const currentRows = rows.filter((row) => row.source !== 'rqa_removed');
    for (const { row } of sortedSourceRows(currentRows, '')) {
        for (const unit of sourceRowUnits(row) ?? []) {
            const abbreviations = sources.get(unit) ?? [];
            sources.set(unit, [...new Set([...abbreviations, sourceAbbreviation(row.source)])]);
        }
    }
    return sources;
};

/**
 * Postal code in uppercase with a space between its two parts (g4t6e1 becomes G4T 6E1), as
 * `format_postal_code_with_space` in Rust; returned as is when not 6 characters
 * @param postalCode Postal code, with or without space
 */
export const formatPostalCode = (postalCode: string): string => {
    const clean = postalCode.replace(/\s/g, '').toUpperCase();
    return clean.length === 6 ? `${clean.slice(0, 3)} ${clean.slice(3)}` : postalCode;
};

/**
 * RQA postal code of each unit of an address
 * @param rows Rows of the sources of the address
 * @returns The formatted postal codes by unit, the address without unit under an empty unit
 */
export const rqaPostalCodesByUnit = (rows: SourceRow[]): Map<string, string> =>
    new Map(
        rows
            .filter((row) => row.source === 'rqa' && rowValue(row, 'code_postal'))
            .map((row) => [sourceRowUnits(row)![0], formatPostalCode(rowValue(row, 'code_postal'))])
    );
