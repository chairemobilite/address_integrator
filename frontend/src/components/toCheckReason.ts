/** Street of the validation summary (see `StreetSummary` in rust/backend/src/cli/street_validation/session.rs) */
type SummaryStreet = { normalized: string; name: string; sources: string[] };

/**
 * Why a street is to check (see `get_keys_to_check`): its name without discriminator is in other
 * sources, e.g. an Odonymie Québec name or an OSM street without `official_name`, otherwise the RQRR street
 * is in several parts
 * @param street Street to check
 * @param others Streets of the summary, among which the street without discriminator
 * @returns Text telling the user what to check
 */
export const toCheckReason = (street: SummaryStreet, others: SummaryStreet[]): string => {
    const base = street.normalized.replace(/ \([^)]*\)$/, '');
    const withoutDiscriminator =
        base !== street.normalized && others.find((other) => other.normalized === base);
    if (!withoutDiscriminator) {
        return 'Rue RQRR en plusieurs parties : confirmer ou scinder';
    }
    const osm = withoutDiscriminator.sources.includes('OSM')
        ? ' (voie OSM sans official_name ou nom usuel conservé)'
        : '';
    return `« ${withoutDiscriminator.name} » sans discriminant dans ${withoutDiscriminator.sources.join(', ')}${osm} : confirmer si c’est la même rue`;
};
