import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import type { StreetDifference } from './combinedStreetModels.js';
import {
    describeOsmMismatch,
    missingDiscriminatorFix,
    type OsmMismatchReason,
} from './OsmMismatchReasons.js';

/** `StreetDifference` (rust/backend/src/api/rqrr.rs) */
type DescribedDifference = StreetDifference & { reasons: OsmMismatchReason[] };

const SOURCE_LABELS = { rqrr: 'RQRR', osm: 'OSM' };

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Changes after each OSM streets download, to compare again */
    osmStreetsVersion: unknown;
    /** Changes after a report or an ignored difference, to compare again */
    ignoredVersion: unknown;
    /** Called with the difference to select and show on the map */
    onSelect: (difference: StreetDifference) => void;
    /** Called after a difference of the list is ignored */
    onIgnored: () => void;
    onError: (message: string) => void;
};

/**
 * Other RQRR road segments and OSM streets of the street of the selected one differing from the other source,
 * each with what differs, a button to select it and a button to ignore its difference without selecting it,
 * except an OSM name missing the RQRR discriminator, which is to correct in OSM: any of them keeps the whole
 * street from being combined. Nothing when no other one differs.
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.osmStreetsVersion Changes after each OSM streets download
 * @param props.ignoredVersion Changes after a report or an ignored difference
 * @param props.onSelect Called with the difference to select
 * @param props.onIgnored Called after a difference of the list is ignored
 * @param props.onError Called with the server error message
 */
const OtherStreetDifferences = ({
    source,
    id,
    osmStreetsVersion,
    ignoredVersion,
    onSelect,
    onIgnored,
    onError,
}: Props): JSX.Element | null => {
    const { t } = useTranslation();
    const [differences, setDifferences] = React.useState<DescribedDifference[]>([]);

    React.useEffect(() => {
        setDifferences([]);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<DescribedDifference[]>('rqrr.streetDifferences', { source, id })
            .then((found) => current && setDifferences(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, osmStreetsVersion, ignoredVersion, onError]);

    const ignore = (difference: StreetDifference) =>
        request<null>('rqrr.setDifferenceIgnored', {
            source: difference.source,
            id: difference.id,
            ignored: true,
        })
            .then(onIgnored)
            .catch((e: Error) => onError(e.message));

    if (differences.length === 0) {
        return null;
    }
    return (
        <>
            <p className="error">
                {t('otherStreetDifferences.title', { count: differences.length })}
            </p>
            <ul>
                {differences.map(({ reasons, ...difference }) => (
                    <li key={`${difference.source}-${difference.id}`}>
                        <button type="button" onClick={() => onSelect(difference)}>
                            {SOURCE_LABELS[difference.source]}
                        </button>{' '}
                        {reasons
                            .map((reason) => describeOsmMismatch(reason, difference.source))
                            .join(' ')}
                        {reasons.every(
                            (reason) => missingDiscriminatorFix(reason, difference.source) === null
                        ) && (
                            <>
                                {' '}
                                <button type="button" onClick={() => ignore(difference)}>
                                    {t('otherStreetDifferences.ignore')}
                                </button>
                            </>
                        )}
                    </li>
                ))}
            </ul>
        </>
    );
};

export default OtherStreetDifferences;
