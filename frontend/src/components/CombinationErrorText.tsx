import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';

/** `CombinationError` (rust/backend/src/db/combined/combination_errors.rs) */
type CombinationError =
    | 'same_name_elsewhere'
    | 'not_combined'
    | 'errored'
    | 'not_in_osm'
    | 'not_in_rqrr_not_reported'
    | 'ignored_with_addresses'
    | 'reported_name_not_combined';

/** `SelectedCombinationError` (rust/backend/src/api/street_validation.rs) */
export type SelectedCombinationError = {
    error: CombinationError;
    /** Matching key of the street name */
    key: string;
    municipalityCode: number;
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Changes after a street is validated, reported or its difference ignored, to check again */
    version: unknown;
    /** Called with the error and the street once read, undefined without error */
    onFound: (found: SelectedCombinationError | undefined) => void;
    onError: (message: string) => void;
};

/**
 * Why the street of the selected RQRR road segment or OSM street is not combined, or is combined with an
 * error, nothing when it is combined or when the street names of its municipality are not validated
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.version Changes when the combined streets may have changed
 * @param props.onFound Called with the error and the street once read, undefined without error
 * @param props.onError Called with the server error message
 */
const CombinationErrorText = ({
    source,
    id,
    version,
    onFound,
    onError,
}: Props): JSX.Element | null => {
    const { t } = useTranslation();
    const [error, setError] = React.useState<CombinationError | null>(null);

    React.useEffect(() => {
        setError(null);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<SelectedCombinationError | null>('combinedStreets.combinationError', { source, id })
            .then((found) => {
                if (current) {
                    setError(found?.error ?? null);
                    onFound(found ?? undefined);
                }
            })
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, version, onFound, onError]);

    // What to do for each error
    return error && <p className="error">{t(`combinationErrorText.${error}`)}</p>;
};

export default CombinationErrorText;
