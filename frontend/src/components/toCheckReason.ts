import i18n from '../i18n.js';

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
 * sources, e.g. an Odonymie Québec name or an OSM street without `official_name` near it, otherwise the RQRR
 * street is in several parts. An OSM street of this name elsewhere is another street: OSM is not named then.
 * @param street Street to check
 * @param others Streets of the summary, among which the street without discriminator
 * @param isNearOsmWithoutDiscriminator Whether an OSM street named without the discriminator is near the
 * street (see `osm_without_discriminator` of the summary)
 * @returns Text telling the user what to check
 */
export const toCheckReason = (
    street: SummaryStreet,
    others: SummaryStreet[],
    isNearOsmWithoutDiscriminator: boolean
): string => {
    const withoutDiscriminator = streetWithoutDiscriminator(street, others);
    const sources = (withoutDiscriminator?.sources ?? []).filter(
        (source) => source !== 'OSM' || isNearOsmWithoutDiscriminator
    );
    if (!withoutDiscriminator || sources.length === 0) {
        return i18n.t('toCheckReason.severalParts');
    }
    return i18n.t(
        isNearOsmWithoutDiscriminator
            ? 'toCheckReason.withoutDiscriminatorInOsm'
            : 'toCheckReason.withoutDiscriminator',
        { name: withoutDiscriminator.name, sources: sources.join(', ') }
    );
};

/** Sources required to combine a street without the user (see `REQUIRED_SOURCES` in models.rs) */
const REQUIRED_SOURCES = ['RQRR', 'PR', 'OSM'];

/**
 * Required sources missing a street
 * @param street Street of the "Absentes d’une source requise" list
 * @returns Abbreviations of the sources, in the order of `REQUIRED_SOURCES`
 */
const missingSources = (street: Pick<SummaryStreet, 'sources'>): string[] =>
    REQUIRED_SOURCES.filter((source) => !street.sources.includes(source));

/**
 * Required sources missing a street, as the note of its row in the list
 * @param street Street of the "Absentes d’une source requise" list
 * @returns Text naming the sources
 */
export const missingSourcesNote = (street: Pick<SummaryStreet, 'sources'>): string =>
    i18n.t('toCheckReason.missingSourcesNote', { sources: missingSources(street).join(', ') });

/**
 * Why a street is not combined: the required sources missing it, with what to do
 * @param street Street of the "Absentes d’une source requise" list
 * @returns Text telling the user what to check
 */
export const missingSourcesReason = (street: SummaryStreet): string => {
    const missing = missingSources(street);
    return i18n.t(
        missing.includes('RQRR') ? 'toCheckReason.missingRqrr' : 'toCheckReason.missingSources',
        { sources: missing.join(', ') }
    );
};
