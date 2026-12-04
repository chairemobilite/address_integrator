import React, { JSX } from 'react';

import { request } from '../socket.js';

/** `CombinationError` (rust/backend/src/db/combined/combination_errors.rs) */
type CombinationError =
    | 'same_name_elsewhere'
    | 'not_combined'
    | 'errored'
    | 'not_in_osm'
    | 'not_in_rqrr_not_reported'
    | 'ignored_with_addresses';

/** What to do for each error */
const DESCRIPTIONS: Record<CombinationError, string> = {
    same_name_elsewhere:
        'Rue non combinée: le RQRR a ce nom à plusieurs endroits de la municipalité. Scinder la rue (liste « À vérifier ») avec un discriminant par partie.',
    not_combined: 'Rue non combinée: à valider dans les listes de la validation des rues.',
    errored: 'Rue combinée en erreur ou sans discriminant: à corriger dans la validation des rues.',
    not_in_osm:
        'Rue combinée sans rue OSM: l’ajouter dans OSM, avec official_name si elle a un discriminant.',
    not_in_rqrr_not_reported:
        'Rue combinée absente du RQRR: signaler au MTMD le tronçon manquant dans le RQRR.',
    ignored_with_addresses:
        'Rue ignorée avec des adresses (RQA, rôle foncier ou DGEQ): corriger son nom ou ne plus l’ignorer.',
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Changes after a street is validated, reported or its difference ignored, to check again */
    version: unknown;
    onError: (message: string) => void;
};

/**
 * Why the street of the selected RQRR road segment or OSM street is not combined, or is combined with an
 * error, nothing when it is combined or when the street names of its municipality are not validated
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.version Changes when the combined streets may have changed
 * @param props.onError Called with the server error message
 */
const CombinationErrorText = ({ source, id, version, onError }: Props): JSX.Element | null => {
    const [error, setError] = React.useState<CombinationError | null>(null);

    React.useEffect(() => {
        setError(null);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<CombinationError | null>('combinedStreets.combinationError', { source, id })
            .then((found) => current && setError(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, version, onError]);

    return error && <p className="error">{DESCRIPTIONS[error]}</p>;
};

export default CombinationErrorText;
