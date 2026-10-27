import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request, socket } from '../socket.js';
import StreetList, { type ListedStreet } from './StreetList.js';
import type { StreetNameLocation } from './StreetSearch.js';

/** Fields used here of `CombinedStreet` (rust/shared/src/types/combined_streets.rs) */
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
    /** No RQRR road segment or OSM street of this name differs from the other source */
    confirmed: boolean;
};

/** `StreetSummary` of the validation session (rust/backend/src/cli/street_validation/session.rs) */
type StreetSummary = {
    normalized: string;
    name: string;
    rqrr_name: string | null;
    sources: string[];
};

/** Fields used here of the `streetValidation.start` summary (rust/backend/src/api/street_validation.rs) */
type StartSummary = {
    saved_perfect_matches: number;
    /** In all the required sources, but differing between RQRR and OSM */
    osm_mismatched: StreetSummary[];
    /** In all the required sources, but in several parts or with an ambiguous discriminator */
    to_check: StreetSummary[];
    /** Not in all the required sources */
    queue: StreetSummary[];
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

const listedCombined = (street: CombinedStreet): ListedStreet => ({
    key: street.normalized,
    name: street.rqrr_name ?? street.corrected ?? street.normalized,
    rqrrName: street.rqrr_name,
    sources: combinedStreetSources(street),
    confirmed: street.confirmed,
});

const listedSummary = (street: StreetSummary): ListedStreet => ({
    key: street.normalized,
    name: street.name,
    rqrrName: street.rqrr_name,
    sources: street.sources,
});

type CombinedStreetsProps = {
    municipalityCode: number;
    municipalityName: string;
    /** Called with the RQRR street of the clicked combined street, shown on the map */
    onSelect: (street: StreetNameLocation) => void;
    onError: (message: string) => void;
};

/**
 * Street validation of a municipality: a button that saves the streets with the same normalized name in
 * RQRR, the property registry and OSM, and the lists of the confirmed combined streets, of the streets
 * differing between RQRR and OSM, of the streets in too few sources and of the ignored streets. The
 * last validation gives the streets differing between RQRR and OSM (before, the unconfirmed combined
 * streets) and the streets in too few sources.
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.onSelect Called with the RQRR street of the clicked combined street
 * @param props.onError Called with the server error message
 */
const CombinedStreets = ({
    municipalityCode,
    municipalityName,
    onSelect,
    onError,
}: CombinedStreetsProps): JSX.Element => {
    const [streets, setStreets] = React.useState<CombinedStreet[]>([]);
    // Progress message while the validation runs, undefined otherwise
    const [progress, setProgress] = React.useState<string>();
    const [summary, setSummary] = React.useState<StartSummary>();

    const load = React.useCallback(
        () =>
            request<CombinedStreet[]>('combinedStreets.list', municipalityCode)
                .then(setStreets)
                .catch((e: Error) => onError(e.message)),
        [municipalityCode]
    );
    React.useEffect(() => {
        load();
    }, [load]);

    const validate = () => {
        setProgress('Démarrage…');
        socket.on('streetValidation.progress', setProgress);
        request<StartSummary>('streetValidation.start', municipalityCode)
            .then((result) => {
                setSummary(result);
                return load();
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => {
                socket.off('streetValidation.progress', setProgress);
                setProgress(undefined);
            });
    };

    // The user confirms that the street is legit: it is kept and combined
    const confirm = (normalized: string) =>
        request<Omit<StartSummary, 'saved_perfect_matches'>>('streetValidation.action', {
            normalized,
            action: 'keep',
        })
            .then((result) => {
                setSummary((current) => current && { ...current, ...result });
                return load();
            })
            .catch((e: Error) => onError(e.message));

    // The RQRR names are searched with the street search, which also gives the segments extent
    const select = (rqrrName: string) =>
        request<StreetNameLocation[]>('rqrr.streetNames', {
            municipalityCodes: [municipalityCode],
            query: rqrrName,
        })
            .then((found) => {
                const street = found.find((s) => s.name === rqrrName);
                if (street) {
                    onSelect(street);
                } else {
                    onError(`Rue RQRR introuvable : ${rqrrName}`);
                }
            })
            .catch((e: Error) => onError(e.message));

    const combined = streets.filter((street) => !street.is_ignored);
    return (
        <section className="combined-streets">
            <h2>Rues de {municipalityName}</h2>
            <WaButton size="s" loading={progress !== undefined} onClick={validate}>
                Valider les rues
            </WaButton>
            {progress && <p>{progress}</p>}
            {summary && <p>{summary.saved_perfect_matches} rues ajoutées (RQRR, PR et OSM)</p>}
            <StreetList
                title="Rues combinées confirmées"
                streets={combined.filter((street) => street.confirmed).map(listedCombined)}
                onSelect={select}
            />
            {summary && (
                <StreetList
                    title="À vérifier : plusieurs parties ou discriminant ambigu"
                    streets={summary.to_check.map(listedSummary)}
                    onSelect={select}
                    action={{ label: 'Confirmer', onClick: confirm }}
                />
            )}
            <StreetList
                title="Différences RQRR / OSM (géométrie ou discriminant)"
                streets={
                    summary
                        ? summary.osm_mismatched.map(listedSummary)
                        : combined.filter((street) => !street.confirmed).map(listedCombined)
                }
                onSelect={select}
            />
            {summary && (
                <StreetList
                    title="Pas dans RQRR, PR et OSM"
                    streets={summary.queue.map(listedSummary)}
                    onSelect={select}
                />
            )}
            <StreetList
                title="Rues ignorées"
                streets={streets.filter((street) => street.is_ignored).map(listedCombined)}
                onSelect={select}
            />
        </section>
    );
};

export default CombinedStreets;
