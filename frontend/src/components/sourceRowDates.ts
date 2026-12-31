import i18n from '../i18n.js';
import { rowValue } from './sourceRowSummary.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/** Day (`YYYY-MM-DD`) of a date or timestamp of a source row, in ISO 8601 */
const day = (value: string): string => value.slice(0, 'YYYY-MM-DD'.length);

/**
 * Month of a version of the RQA, e.g. `février 2026`: a version is a monthly file, dated the first day of its month
 * @param version Date of the version, `YYYY-MM-DD`
 */
export const rqaVersionMonth = (version: string): string =>
    new Intl.DateTimeFormat(i18n.language, {
        month: 'long',
        year: 'numeric',
        timeZone: 'UTC',
    }).format(new Date(version));

/**
 * Dates of a source row given by the source itself, telling how old its address is (not the dates of its import in
 * the database): the year of entry of a property registry unit and the year of construction of its building, the
 * creation and last modification days of a RQA address, the last update day of a DGEQ address; with the versions of the
 * RQA before and after the addition of an address, unless it is in the first one of the history, or its removal
 * @param row Source row
 * @returns The dates (e.g. `entrée 2014 · construit 1957`), empty when the row has none or for another source
 */
export const sourceRowDates = (row: SourceRow): string => {
    const value = (column: string) => rowValue(row, column);
    const dates: Partial<Record<SourceRow['source'], string[]>> = {
        pr: [
            value('date_entree') &&
                i18n.t('sourceRowDates.entered', { year: value('date_entree') }),
            // A unit without building (e.g. a vacant lot) has no year of construction
            value('building_start_date')
                ? i18n.t('sourceRowDates.built', { year: value('building_start_date') })
                : i18n.t('sourceRowDates.noBuildYear'),
        ],
        rqa: [
            value('date_creation') &&
                i18n.t('sourceRowDates.created', { day: day(value('date_creation')) }),
            value('date_modification') &&
                i18n.t('sourceRowDates.modified', { day: day(value('date_modification')) }),
            value('version_precedente') &&
                i18n.t('sourceRowDates.addedBetween', {
                    from: rqaVersionMonth(value('version_precedente')),
                    to: rqaVersionMonth(value('premiere_version')),
                }),
        ],
        rqa_removed: [
            value('date_creation') &&
                i18n.t('sourceRowDates.created', { day: day(value('date_creation')) }),
            value('date_fin') && i18n.t('sourceRowDates.ended', { day: day(value('date_fin')) }),
            value('version_suivante') &&
                i18n.t('sourceRowDates.removedBetween', {
                    from: rqaVersionMonth(value('last_version')),
                    to: rqaVersionMonth(value('version_suivante')),
                }),
        ],
        dgeq: [
            value('last_update') &&
                i18n.t('sourceRowDates.updated', { day: day(value('last_update')) }),
        ],
    };
    return (dates[row.source] ?? []).filter(Boolean).join(' · ');
};
