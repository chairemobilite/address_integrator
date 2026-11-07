import React, { JSX } from 'react';

import { request } from '../socket.js';

/** Civic number of a property registry range missing in the RQA, to keep by hand (see `RangeSummary` in
 * matched_addresses/mod.rs) */
export type RangeCandidate = {
    numero: number;
    /** `dgeq`, `osm`, `borne_pr` (a bound of the range) */
    sources: string[];
    /** Kept as a combined address, reported to the RQA */
    conservee: boolean;
};

/** Labels of the sources of a candidate */
const SOURCES: Record<string, string> = { dgeq: 'DGEQ', osm: 'OSM', borne_pr: 'borne PR' };

/** Warnings of a property registry range not handled (`avertissement_plage`) */
export const RANGE_WARNINGS: Record<string, string> = {
    suffixe_unite: 'Suffixes ou unités dans la plage : pas encore traités, à valider plus tard',
    trop_longue: 'Plage trop longue : pas décomposée en numéros civiques',
};

/**
 * Checkboxes of the civic numbers of a property registry range missing in the RQA: a checked one is kept as a
 * combined address and reported to the RQA (`keep` decision)
 * @param props.idProvinc Property registry unit of the range
 * @param props.street Property registry street name of the range
 * @param props.candidates Civic numbers to keep
 * @param props.onChange Called after a civic number is kept or no longer kept
 * @param props.onError Called with the message of a failed request
 */
const RangeCandidates = ({
    idProvinc,
    street,
    candidates,
    onChange,
    onError,
}: {
    idProvinc: string;
    street: string;
    candidates: RangeCandidate[];
    onChange: () => void;
    onError: (message: string) => void;
}): JSX.Element => {
    const toggle = (numero: number, keep: boolean) => {
        const address = { source: 'pr', id_provinc: idProvinc, numero, odonyme: street };
        request(
            keep ? 'addresses.decide' : 'addresses.undoDecision',
            keep ? { ...address, action: 'keep' } : address
        )
            .then(onChange)
            .catch((error: Error) => onError(error.message));
    };
    return (
        <fieldset>
            <legend>Adresses à conserver (absentes du RQA, signalées au RQA)</legend>
            {candidates.map(({ numero, sources, conservee }) => (
                <label key={numero} className="range-candidate">
                    <input
                        type="checkbox"
                        checked={conservee}
                        onChange={(e) => toggle(numero, e.target.checked)}
                    />{' '}
                    {numero}{' '}
                    <small>{sources.map((source) => SOURCES[source] ?? source).join(', ')}</small>
                </label>
            ))}
        </fieldset>
    );
};

export default RangeCandidates;
