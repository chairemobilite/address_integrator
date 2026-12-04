import i18n from '../i18n.js';
import { rowValue } from './sourceRowSummary.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/**
 * Description of the use of a source row, with its code: the category of a RQA address (e.g. `Service (SERV)`), the
 * use of a property registry unit (e.g. `Logement (1000)`)
 * @param row Source row
 * @returns The description, the code alone when unknown, empty without code or for another source
 */
export const sourceRowDescription = (row: SourceRow): string => {
    const [code, description] =
        row.source === 'rqa'
            ? [
                  rowValue(row, 'categorie'),
                  // Descriptions of the categories of the RQA addresses, derived from the use code of the assessment
                  // roll with the classification of the MAMH (Guide d'utilisation du RQA, MRNF,
                  // references/rqa/Guide_d_utilisation_RQA.pdf); SACO: without use code in the assessment roll,
                  // mostly without assessment unit
                  i18n.t(`rqaCategories.${rowValue(row, 'categorie')}`, { defaultValue: '' }),
              ]
            : row.source === 'pr'
              ? [rowValue(row, 'code_utilisation'), rowValue(row, 'code_utilisation_description')]
              : ['', ''];
    if (!code) {
        return '';
    }
    return description ? `${description} (${code})` : code;
};
