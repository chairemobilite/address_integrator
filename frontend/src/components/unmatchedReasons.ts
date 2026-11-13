import type { AddressAction } from './AddressDecisionMenu.js';

/** Why a property registry address is not combined (see `Unmatched` in the api-server) */
export const UNMATCHED_REASONS: Record<string, string> = {
    doubtful: 'Section douteuse',
    not_simple: 'Suffixe, unité ou plage',
    not_in_rqa: 'Absente du RQA',
    invalid_suffix: 'Suffixe RQA à valider',
    range: 'Plage PR : numéros absents du RQA',
    not_in_pr: 'Absente du rôle foncier (RQA seulement)',
    pr_on_other_street: 'Point PR plus près d’une autre rue (point RQA sur sa rue)',
    civic_out_of_sequence: 'Numéro hors séquence sur sa rue (nom de rue PR douteux)',
};

/** Why a RQA address without property registry address is ignored without a saved decision (`ignoree_auto`, see
 * `is_ignored_automatically` in the api-server) */
export const AUTO_IGNORED_REASON =
    'Terrain vague (TEVA) sans adresse du rôle foncier ni d’OSM : ignorée automatiquement, sans être enregistrée';

/**
 * Decision taken by hand on an address not combined, which is then no longer to validate: its saved decision, else
 * `report` for an address only reported to the RQA or the MAMH, none without any
 * @param properties Properties of the address: its `decision`, and whether it is reported to the RQA (`signalee`) or
 * the MAMH (`signalee_mamh`)
 * @returns The decision, null without any
 */
export const unmatchedDecision = (
    properties: { [name: string]: unknown } | null | undefined
): AddressAction | null => {
    if (properties?.decision) {
        return properties.decision as AddressAction;
    }
    return properties?.signalee === true || properties?.signalee_mamh === true ? 'report' : null;
};
