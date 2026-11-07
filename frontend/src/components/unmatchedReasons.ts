/** Why a property registry address is not combined (see `Unmatched` in the api-server) */
export const UNMATCHED_REASONS: Record<string, string> = {
    doubtful: 'Section douteuse',
    not_simple: 'Suffixe, unité ou plage',
    not_in_rqa: 'Absente du RQA',
    invalid_suffix: 'Suffixe RQA à valider',
    range: 'Plage PR : numéros absents du RQA',
    pr_on_other_street: 'Point PR plus près d’une autre rue (point RQA sur sa rue)',
    rqa_on_other_street: 'Point RQA plus près d’une autre rue (point PR sur sa rue)',
};
