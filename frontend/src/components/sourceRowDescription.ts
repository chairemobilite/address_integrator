import { rowValue } from './sourceRowSummary.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/**
 * Descriptions of the categories of the RQA addresses (`categorie`), derived from the use code of the assessment roll
 * with the classification of the MAMH (Guide d'utilisation du RQA, MRNF, references/rqa/Guide_d_utilisation_RQA.pdf)
 */
export const RQA_CATEGORIES: Record<string, string> = {
    AGRI: 'Agricole',
    COMM: 'Commercial',
    EXMI: 'Exploitation minière et services connexes',
    FORE: 'Forestier',
    INLO: 'Industrie lourde',
    INLE: 'Industrie légère',
    INST: 'Institutionnel',
    PARE: 'Parc et récréation',
    PCPA: 'Pêche, chasse, piégeage et activité connexe',
    REHE: 'Restauration et hébergement',
    RESI: 'Résidentiel',
    REIN: 'Résidentiel institutionnel',
    SERV: 'Service',
    TEVA: 'Terrain vague',
    TRIN: 'Transport et infrastructure',
    // Without use code in the assessment roll, mostly without assessment unit
    SACO: 'Sans correspondance au rôle d’évaluation',
    VILL: 'Villégiature',
};

/**
 * Description of the use of a source row, with its code: the category of a RQA address (e.g. `Service (SERV)`), the
 * use of a property registry unit (e.g. `Logement (1000)`)
 * @param row Source row
 * @returns The description, the code alone when unknown, empty without code or for another source
 */
export const sourceRowDescription = (row: SourceRow): string => {
    const [code, description] =
        row.source === 'rqa'
            ? [rowValue(row, 'categorie'), RQA_CATEGORIES[rowValue(row, 'categorie')]]
            : row.source === 'pr'
              ? [rowValue(row, 'code_utilisation'), rowValue(row, 'code_utilisation_description')]
              : ['', ''];
    if (!code) {
        return '';
    }
    return description ? `${description} (${code})` : code;
};
