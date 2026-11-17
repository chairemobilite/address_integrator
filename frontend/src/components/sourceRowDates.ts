import { rowValue } from './sourceRowSummary.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/** Day (`YYYY-MM-DD`) of a date or timestamp of a source row, in ISO 8601 */
const day = (value: string): string => value.slice(0, 'YYYY-MM-DD'.length);

/**
 * Dates of a source row given by the source itself, telling how old its address is (not the dates of its import in
 * the database): the year of entry of a property registry unit and the year of construction of its building, the
 * creation and last modification days of a RQA address, the last update day of a DGEQ address
 * @param row Source row
 * @returns The dates (e.g. `entrée 2014 · construit 1957`), empty when the row has none or for another source
 */
export const sourceRowDates = (row: SourceRow): string => {
    const value = (column: string) => rowValue(row, column);
    const dates: Partial<Record<SourceRow['source'], string[]>> = {
        pr: [
            value('date_entree') && `entrée ${value('date_entree')}`,
            // A unit without building (e.g. a vacant lot) has no year of construction
            value('building_start_date')
                ? `construit ${value('building_start_date')}`
                : 'sans année de construction',
        ],
        rqa: [
            value('date_creation') && `créée ${day(value('date_creation'))}`,
            value('date_modification') && `modifiée ${day(value('date_modification'))}`,
        ],
        dgeq: [value('last_update') && `mise à jour ${day(value('last_update'))}`],
    };
    return (dates[row.source] ?? []).filter(Boolean).join(' · ');
};
