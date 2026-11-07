/** Why a property registry address is not combined (see `Unmatched` in the api-server) */
export const UNMATCHED_REASONS: Record<string, string> = {
    doubtful: 'Section douteuse',
    not_simple: 'Suffixe, unité ou plage',
    not_in_rqa: 'Absente du RQA',
    invalid_suffix: 'Suffixe RQA à valider',
    range: 'Plage PR : numéros absents du RQA',
};
