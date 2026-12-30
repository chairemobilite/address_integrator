import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import i18n from '../i18n.js';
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

/**
 * Warning of a property registry range not handled
 * @param warning Code of the warning (`avertissement_plage`)
 * @returns Its text, the code itself when unknown
 */
export const rangeWarningText = (warning: string): string =>
    i18n.t(`rangeCandidates.warnings.${warning}`, { defaultValue: warning });

/**
 * Checkboxes of the civic numbers of a property registry range missing in the RQA: a checked one is kept as a
 * combined address and reported to the RQA (`keep` decision); once unchecked, its other decisions (e.g. its report
 * to the MAMH or its moved point) stay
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
    const { t } = useTranslation();
    const toggle = (numero: number, keep: boolean) => {
        const address = { source: 'pr', id_provinc: idProvinc, numero, odonyme: street };
        request(
            keep ? 'addresses.decide' : 'addresses.undoAction',
            keep ? { ...address, action: 'keep' } : address
        )
            .then(onChange)
            .catch((error: Error) => onError(error.message));
    };
    return (
        <fieldset>
            <legend>{t('rangeCandidates.legend')}</legend>
            {candidates.map(({ numero, sources, conservee }) => (
                <label key={numero} className="range-candidate">
                    <input
                        type="checkbox"
                        checked={conservee}
                        onChange={(e) => toggle(numero, e.target.checked)}
                    />{' '}
                    {numero}{' '}
                    <small>
                        {sources
                            .map((source) =>
                                t(`rangeCandidates.sources.${source}`, { defaultValue: source })
                            )
                            .join(', ')}
                    </small>
                </label>
            ))}
        </fieldset>
    );
};

export default RangeCandidates;
