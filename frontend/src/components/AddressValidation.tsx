import React, { JSX } from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import { UNMATCHED_REASONS } from './unmatchedReasons.js';

type Props = {
    municipalityCode: number;
    municipalityName: string;
    /** Addresses in the map view (see `MatchedAddresses`), none below the minimum zoom */
    addresses?: FeatureCollection;
    /** Called with `[west, south, east, north]` of an address clicked in the list */
    onLocate: (bounds: [number, number, number, number]) => void;
    /** Called after an ignored address is no longer ignored */
    onDecisionChange: () => void;
    onError: (message: string) => void;
};

/** Point addresses of the municipality not combined, ignored by hand or not, by street and civic number */
const unmatchedAddresses = (
    addresses: FeatureCollection | undefined,
    municipalityCode: number,
    ignored: boolean
): Feature<Point>[] =>
    (addresses?.features ?? [])
        .filter(
            (feature): feature is Feature<Point> =>
                feature.properties?.combinee === false &&
                feature.properties.ignoree === ignored &&
                feature.properties.code === municipalityCode &&
                feature.geometry.type === 'Point'
        )
        .sort(
            (a, b) =>
                String(a.properties?.odonyme).localeCompare(String(b.properties?.odonyme)) ||
                a.properties?.numero - b.properties?.numero
        );

/**
 * Address validation of a municipality, shown in the side panel instead of the street names validation: the
 * property registry addresses in the map view not combined yet, by street and civic number, and those ignored by
 * hand, which can be no longer ignored
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.addresses Addresses in the map view, with `combinee`, `raison` and `code`
 * @param props.onLocate Called with the bounds of an address clicked in the list
 * @param props.onDecisionChange Called after an ignored address is no longer ignored
 * @param props.onError Called with the message of a failed request
 */
const AddressValidation = ({
    municipalityCode,
    municipalityName,
    addresses,
    onLocate,
    onDecisionChange,
    onError,
}: Props): JSX.Element => {
    const unmatched = React.useMemo(
        () => unmatchedAddresses(addresses, municipalityCode, false),
        [addresses, municipalityCode]
    );
    const ignored = React.useMemo(
        () => unmatchedAddresses(addresses, municipalityCode, true),
        [addresses, municipalityCode]
    );
    const unignore = (feature: Feature<Point>) => {
        const { id_provinc, numero, odonyme } = feature.properties ?? {};
        request('addresses.unignore', { id_provinc, numero, odonyme })
            .then(onDecisionChange)
            .catch((e: Error) => onError(e.message));
    };
    const item = (feature: Feature<Point>, ignoredItem: boolean) => {
        const { numero, odonyme, raison, raison_ignoree, id_provinc } = feature.properties ?? {};
        const [longitude, latitude] = feature.geometry.coordinates;
        return (
            <li key={`${id_provinc} ${numero} ${odonyme}`}>
                <button
                    type="button"
                    onClick={() => onLocate([longitude, latitude, longitude, latitude])}
                >
                    {numero} {odonyme}
                </button>{' '}
                <small>
                    {ignoredItem ? raison_ignoree : (UNMATCHED_REASONS[raison] ?? raison)}
                </small>
                {ignoredItem && (
                    <>
                        {' '}
                        <WaButton size="s" appearance="plain" onClick={() => unignore(feature)}>
                            Annuler
                        </WaButton>
                    </>
                )}
            </li>
        );
    };

    return (
        <section>
            <h2>
                Adresses de {municipalityName} ({municipalityCode})
            </h2>
            {addresses === undefined ? (
                <p>Zoomer davantage pour voir les adresses.</p>
            ) : (
                <>
                    <h3>Non combinées dans la vue ({unmatched.length})</h3>
                    <ul className="unmatched-addresses">
                        {unmatched.map((feature) => item(feature, false))}
                    </ul>
                    {ignored.length > 0 && (
                        <>
                            <h3>Ignorées dans la vue ({ignored.length})</h3>
                            <ul className="unmatched-addresses">
                                {ignored.map((feature) => item(feature, true))}
                            </ul>
                        </>
                    )}
                </>
            )}
        </section>
    );
};

export default AddressValidation;
