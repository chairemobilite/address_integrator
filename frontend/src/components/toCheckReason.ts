/** Street of the validation summary (see `StreetSummary` in rust/backend/src/cli/street_validation/session.rs) */
type SummaryStreet = { normalized: string; name: string; sources: string[] };

/**
 * Street of the summary with the name of `street` without its discriminator
 * @param street Street with a discriminator
 * @param others Streets of the summary
 * @returns The street without discriminator, undefined when none or when `street` has no discriminator
 */
export const streetWithoutDiscriminator = <T extends SummaryStreet>(
    street: SummaryStreet,
    others: T[]
): T | undefined => {
    const base = street.normalized.replace(/ \([^)]*\)$/, '');
    return base === street.normalized
        ? undefined
        : others.find((other) => other.normalized === base);
};

/**
 * Why a street is to check (see `get_keys_to_check`): its name without discriminator is in other
 * sources, e.g. an Odonymie Québec name or an OSM street without `official_name`, otherwise the RQRR street
 * is in several parts
 * @param street Street to check
 * @param others Streets of the summary, among which the street without discriminator
 * @returns Text telling the user what to check
 */
export const toCheckReason = (street: SummaryStreet, others: SummaryStreet[]): string => {
    const withoutDiscriminator = streetWithoutDiscriminator(street, others);
    if (!withoutDiscriminator) {
        return 'Rue RQRR en plusieurs parties : confirmer ou scinder';
    }
    const osm = withoutDiscriminator.sources.includes('OSM')
        ? ' (voie OSM sans official_name ou nom usuel conservé)'
        : '';
    return `« ${withoutDiscriminator.name} » sans discriminant dans ${withoutDiscriminator.sources.join(', ')}${osm} : confirmer si c’est la même rue`;
};

/** Sources required to combine a street without the user (see `REQUIRED_SOURCES` in models.rs) */
const REQUIRED_SOURCES = ['RQRR', 'PR', 'OSM'];

/**
 * Why a street is not combined: the required sources missing it, with what to do
 * @param street Street of the "Pas dans RQRR, PR et OSM" list
 * @returns Text telling the user what to check
 */
export const missingSourcesReason = (street: SummaryStreet): string => {
    const missing = REQUIRED_SOURCES.filter((source) => !street.sources.includes(source));
    return missing.includes('RQRR')
        ? `Absente de ${missing.join(', ')} : pas de tronçon RQRR à combiner`
        : `Absente de ${missing.join(', ')} : confirmer si la rue existe, sinon signaler ses tronçons au MTMD`;
};
