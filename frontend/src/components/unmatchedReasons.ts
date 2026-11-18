import type { AddressAction } from './AddressDecisionMenu.js';

/** Why a property registry address is not combined (see `Unmatched` in the api-server) */
export const UNMATCHED_REASONS: Record<string, string> = {
    doubtful: 'Section douteuse',
    not_simple: 'Suffixe, unité ou plage',
    not_in_rqa: 'Absente du RQA',
    rqa_of_other_unit:
        'Absente du RQA : son adresse RQA est celle d’une autre unité du rôle (matricule)',
    invalid_suffix: 'Suffixe RQA à valider',
    range: 'Plage PR : numéros absents du RQA',
    not_in_pr: 'Absente du rôle foncier (RQA seulement)',
    pr_on_other_street: 'Point PR plus près d’une autre rue (point RQA sur sa rue)',
    civic_out_of_sequence: 'Numéro hors séquence sur sa rue (nom de rue PR douteux)',
    ignored: 'Combinée automatiquement, ignorée à la main',
};

/** Why a RQA address without property registry address is ignored without a saved decision (`ignoree_auto`, see
 * `is_ignored_automatically` in the api-server) */
export const AUTO_IGNORED_REASON =
    'Terrain vague (TEVA) sans adresse du rôle foncier ni d’OSM : ignorée automatiquement, sans être enregistrée';

/** Names of the sources of an ignored address which can change (`SOURCES` of `matched_addresses/ignored.rs` in the
 * api-server) */
const CHANGED_SOURCE_LABELS: Record<string, string> = {
    pr: 'rôle foncier',
    rqa: 'RQA',
    dgeq: 'DGEQ',
    osm: 'OSM',
};

/**
 * Why an address is to validate again (`a_revalider`): ignored, with the sources which changed since
 * (`sources_modifiees`), else postponed, its source having changed since
 * @param changedSources Sources of the ignored address which changed since, none for a postponed address
 * @returns The text
 */
export const revalidationText = (changedSources: string[] | null | undefined): string =>
    changedSources
        ? `Ignorée, à revalider : ${changedSources
              .map((source) => CHANGED_SOURCE_LABELS[source] ?? source)
              .join(', ')} modifié depuis`
        : 'Reportée, à revalider : la source a changé depuis';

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
