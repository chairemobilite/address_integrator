import type { FeatureCollection, Point } from 'geojson';

import type { ListedStreet } from './StreetList.js';

/** `MismatchedStreet` (rust/backend/src/db/rqrr/osm_mismatches.rs) */
export type MismatchedStreet = {
    source: 'rqrr' | 'osm';
    id: number;
    /** `[west, south, east, north]` in WGS84 */
    bounds: [number, number, number, number];
};

/** Steps of the streets to correct, in their order (`CorrectionStep` in
 * rust/backend/src/db/combined/combination_errors.rs) */
export const CORRECTION_STEPS = ['split', 'official_name', 'other'] as const;
export type CorrectionStep = (typeof CORRECTION_STEPS)[number];

/** RQRR road segment or OSM street to select, and extent to fit on the map */
export type StreetDifference = MismatchedStreet & {
    /** For a street to correct (`StreetToCorrect` in rust/backend/src/db/combined/combination_errors.rs), the
     * step at which it is corrected: `split` for a street to split or to check, `official_name` when it stands
     * for all the OSM streets of a street missing the discriminator of the RQRR, to correct in OSM */
    step?: CorrectionStep;
};

/** OSM street (`NamedOsmStreet` in rust/backend/src/db/openstreetmap/named_streets.rs) */
export type NamedOsmStreet = Omit<MismatchedStreet, 'source'>;

/** First OSM street to select and property registry points of a street without RQRR, and their extent */
export type StreetLocation = {
    osmId?: number;
    prAddresses: FeatureCollection<Point>;
    bounds: MismatchedStreet['bounds'];
};

/** Fields used here of `CombinedStreet` (rust/shared/src/types/combined_streets.rs) */
/** Language of a combined street name, see `street_languages.rs` */
export type StreetLanguage = 'fr' | 'en';

export type CombinedStreet = {
    id: number;
    normalized: string;
    corrected: string | null;
    rqrr_name: string | null;
    is_in_rqrr: boolean;
    is_in_pr: boolean;
    is_in_osm: boolean;
    is_in_qo: boolean;
    is_in_dgeq: boolean;
    is_ignored: boolean;
    /** Complete, see `is_complete` of the backend */
    confirmed: boolean;
    /** Normalized name of the split street, for a section with a discriminator to propose to the RQRR */
    split_from: string | null;
    /** Actions of the user on the street, in French (`get_manual_actions`) */
    manual_actions: string[];
    /** Confirmed by the user: the confirmation can be undone */
    is_confirmed_by_user: boolean;
    /** Language of the name, none before the validation sets it */
    language: StreetLanguage | null;
};

/** `StreetSummary` of the validation session (rust/backend/src/cli/street_validation/session.rs) */
export type StreetSummary = {
    normalized: string;
    name: string;
    rqrr_name: string | null;
    sources: string[];
    /** Whether the name has parentheses that are not a known discriminator: to correct, ignore or postpone */
    has_invalid_parentheses: boolean;
};

/** Fields used here of the `streetValidation.start` summary (rust/backend/src/api/street_validation.rs) */
export type StartSummary = {
    saved_perfect_matches: number;
    /** In all the required sources, but differing between RQRR and OSM, not combined yet */
    osm_mismatched: StreetSummary[];
    /** In all the required sources, but in several parts or with an ambiguous discriminator */
    to_check: StreetSummary[];
    /**
     * Normalized names of the `to_check` streets with an OSM street named without their discriminator near
     * them; not in a summary saved without it
     */
    osm_without_discriminator?: string[];
    /** Not in all the required sources */
    queue: StreetSummary[];
    /**
     * Whether the whole validation ran and nothing changed the streets since: not after the streets were
     * combined again following an OSM download or a decision, nor after an action
     */
    fully_validated?: boolean;
};

/** Source abbreviations shown for each combined street, in display order */
const SOURCE_FLAGS: [string, keyof CombinedStreet][] = [
    ['RQRR', 'is_in_rqrr'],
    ['PR', 'is_in_pr'],
    ['OSM', 'is_in_osm'],
    ['QO', 'is_in_qo'],
    ['DGEQ', 'is_in_dgeq'],
];

/**
 * Abbreviations of the sources containing the combined street
 * @param street Combined street
 * @returns Source abbreviations, e.g. `['RQRR', 'PR', 'OSM']`
 */
export const combinedStreetSources = (street: CombinedStreet): string[] =>
    SOURCE_FLAGS.filter(([, flag]) => street[flag]).map(([abbreviation]) => abbreviation);

/**
 * Whether a combined street of the municipality is neither complete nor ignored, with or without an action
 * of the user: its addresses are not compared with OSM
 * @param streets Combined streets of the municipality
 * @returns `true` when at least one is incomplete
 */
export const hasIncompleteStreet = (streets: CombinedStreet[]): boolean =>
    streets.some((street) => !street.is_ignored && !street.confirmed);

export const listedCombined = (street: CombinedStreet): ListedStreet => ({
    key: street.normalized,
    // The corrected name has the discriminators added by hand, which the RQRR name has not
    name: street.corrected ?? street.rqrr_name ?? street.normalized,
    rqrrName: street.rqrr_name,
    sources: combinedStreetSources(street),
    confirmed: street.confirmed,
    manual: street.manual_actions.length > 0,
    splitFrom: street.split_from,
});

export const listedSummary = (street: StreetSummary): ListedStreet => ({
    key: street.normalized,
    name: street.name,
    rqrrName: street.rqrr_name,
    sources: street.sources,
    hasInvalidParentheses: street.has_invalid_parentheses,
});

/** Street linked to another name by the user (`combinedStreets.linked`) */
export type LinkedStreet = {
    normalized: string;
    action: 'replace' | 'add_alternate' | 'edit';
    /** Names of the street and of its target (or its correction) */
    name: string;
    target: string;
    /** Combined street of the target (or of the correction) */
    combined_street_id: number | null;
};

/** Street marked as errored by the user (`combinedStreets.errored`) */
export type ErroredStreet = {
    normalized: string;
    name: string;
    reason: string | null;
};
