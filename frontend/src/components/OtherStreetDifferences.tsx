import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import type { StreetDifference } from './combinedStreetModels.js';
import {
    attachToOsmStreet,
    describeOsmMismatch,
    missingDiscriminatorFix,
    streetsToAttach,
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
    /** Called after a difference of the list is ignored, or no longer */
    onIgnored: () => void;
    onError: (message: string) => void;
};

/**
 * Other RQRR road segments and OSM streets of the street of the selected one differing from the other source,
 * each with what differs, a button to select it and a button to ignore its difference without selecting it,
 * except an OSM name missing the RQRR discriminator, which is to correct in OSM: any of them keeps the whole
 * street from being combined. A wrong RQRR discriminator has a button attaching the road segments to the OSM street. A button ignores all those that can be at once. Those ignored here stay listed with a button to cancel, until another street is
 * selected. Nothing when no other one differs and none was ignored here.
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.osmStreetsVersion Changes after each OSM streets download
 * @param props.ignoredVersion Changes after a report or an ignored difference
 * @param props.onSelect Called with the difference to select
 * @param props.onIgnored Called after a difference of the list is ignored, or no longer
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

    // Differences ignored with the button of this list, no longer among the differences of the street
    const [ignored, setIgnored] = React.useState<DescribedDifference[]>([]);
    React.useEffect(() => setIgnored([]), [source, id]);
    const isSame = (difference: StreetDifference) => (other: StreetDifference) =>
        other.source === difference.source && other.id === difference.id;

    const setDifferencesIgnored = (changed: DescribedDifference[], isIgnored: boolean) =>
        Promise.all(
            changed.map((difference) =>
                request<null>('rqrr.setDifferenceIgnored', {
                    source: difference.source,
                    id: difference.id,
                    ignored: isIgnored,
                })
            )
        )
            .then(() => {
                setIgnored((current) => [
                    ...current.filter((other) => !changed.some(isSame(other))),
                    ...(isIgnored ? changed : []),
                ]);
                onIgnored();
            })
            .catch((e: Error) => onError(e.message));
    // An OSM name missing the RQRR discriminator is to correct in OSM
    const ignorable = differences.filter(({ reasons, source: differenceSource }) =>
        reasons.every((reason) => missingDiscriminatorFix(reason, differenceSource) === null)
    );

    if (differences.length === 0 && ignored.length === 0) {
        return null;
    }
    const describe = ({ reasons, source: differenceSource }: DescribedDifference) =>
        reasons.map((reason) => describeOsmMismatch(reason, differenceSource)).join(' ');
    return (
        <>
            {differences.length > 0 && (
                <p className="error">
                    {t('otherStreetDifferences.title', { count: differences.length })}
                </p>
            )}
            {ignorable.length > 1 && (
                <button type="button" onClick={() => setDifferencesIgnored(ignorable, true)}>
                    {t('otherStreetDifferences.ignoreAll', { count: ignorable.length })}
                </button>
            )}
            <ul>
                {ignored
                    .filter((difference) => !differences.some(isSame(difference)))
                    .map((difference) => (
                        <li key={`ignored-${difference.source}-${difference.id}`}>
                            {SOURCE_LABELS[difference.source]} {describe(difference)}{' '}
                            <em>{t('otherStreetDifferences.ignored')}</em>{' '}
                            <button
                                type="button"
                                onClick={() => setDifferencesIgnored([difference], false)}
                            >
                                {t('otherStreetDifferences.cancel')}
                            </button>
                        </li>
                    ))}
                {differences.map((described) => {
                    const { source: differenceSource, id: differenceId, bounds } = described;
                    const difference = { source: differenceSource, id: differenceId, bounds };
                    return (
                        <li key={`${difference.source}-${difference.id}`}>
                            <button type="button" onClick={() => onSelect(difference)}>
                                {SOURCE_LABELS[difference.source]}
                            </button>{' '}
                            {describe(described)}
                            {ignorable.includes(described) && (
                                <>
                                    {' '}
                                    <button
                                        type="button"
                                        onClick={() => setDifferencesIgnored([described], true)}
                                    >
                                        {t('otherStreetDifferences.ignore')}
                                    </button>
                                </>
                            )}
                            {described.reasons.map((reason) => {
                                const toAttach = streetsToAttach(reason, differenceSource);
                                return (
                                    toAttach && (
                                        <React.Fragment key={reason.name}>
                                            {' '}
                                            <button
                                                type="button"
                                                title={t('osmMismatchReasons.attachTitle')}
                                                onClick={() =>
                                                    attachToOsmStreet(
                                                        reason.municipality_code,
                                                        toAttach
                                                    )
                                                        .then(onIgnored)
                                                        .catch((e: Error) => onError(e.message))
                                                }
                                            >
                                                {t('osmMismatchReasons.attach', {
                                                    name: toAttach.osmStreet.original,
                                                })}
                                            </button>
                                        </React.Fragment>
                                    )
                                );
                            })}
                        </li>
                    );
                })}
            </ul>
        </>
    );
};

export default OtherStreetDifferences;
