import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';

import { request, socket } from '../socket.js';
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
    /** No RQRR road segment or OSM street of this name differs from the other source */
    confirmed: boolean;
};

/** Fields used here of the `streetValidation.start` summary (rust/backend/src/api/street_validation.rs) */
type StartSummary = {
    saved_perfect_matches: number;
    /** Perfect matches not saved, differing between RQRR and OSM */
    perfect_matches_to_save: number;
    queue: unknown[];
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

type CombinedStreetsProps = {
    municipalityCode: number;
    municipalityName: string;
    /** Called with the RQRR street of the clicked combined street, shown on the map */
    onSelect: (street: StreetNameLocation) => void;
    onError: (message: string) => void;
};

/**
 * Street validation button and list of the combined streets of a municipality. The validation saves the
 * streets with the same normalized name in RQRR, the property registry and OSM.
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

    return (
        <WaDetails summary={`Rues combinées, ${municipalityName} (${streets.length})`}>
            <WaButton size="s" loading={progress !== undefined} onClick={validate}>
                Valider les rues
            </WaButton>
            {progress && <p>{progress}</p>}
            {summary && (
                <p>
                    {summary.saved_perfect_matches} rues ajoutées (RQRR, PR et OSM),{' '}
                    {summary.perfect_matches_to_save} en attente d'une correction RQRR / OSM,{' '}
                    {summary.queue.length} à valider
                </p>
            )}
            <ul className="search-results">
                {streets.map((street) => (
                    <li key={street.id}>
                        <button
                            type="button"
                            disabled={!street.rqrr_name}
                            onClick={() => street.rqrr_name && select(street.rqrr_name)}
                        >
                            <span
                                className="combined-street-confirmed"
                                title={
                                    street.confirmed
                                        ? 'Confirmée : aucune différence RQRR / OSM'
                                        : 'Différence RQRR / OSM à corriger ou ignorer'
                                }
                            >
                                {street.confirmed ? '✓' : ''}
                            </span>
                            {street.rqrr_name ?? street.corrected ?? street.normalized}
                            <small>{combinedStreetSources(street).join(' ')}</small>
                        </button>
                    </li>
                ))}
            </ul>
        </WaDetails>
    );
};

export default CombinedStreets;
