import React from 'react';
import { useTranslation } from 'react-i18next';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { ADDRESS_COLORS } from './addressColors.js';
import MapToggleControl from './MapToggleControl.js';
import { AddressPoints } from './StreetAddresses.js';

/** Id of the map source of the addresses, its layer id is followed by `-points` */
export const REMOVED_RQA_ADDRESSES_ID = 'removed-rqa-addresses';

type Props = {
    municipalityCodes: number[];
    /** Called with the message of a failed request */
    onError: (message: string) => void;
};

/**
 * Addresses removed from the RQA in the selected municipalities, as rings of the color of the RQA at their last known
 * point, with the map button showing them: hidden by default, and loaded when shown. Must be a child of the
 * react-map-gl `Map`.
 */
const RemovedRqaAddresses: React.FC<Props> = ({ municipalityCodes, onError }) => {
    const { t } = useTranslation();
    const [shown, setShown] = React.useState(false);
    const [addresses, setAddresses] = React.useState<FeatureCollection>();
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => {
        setAddresses(undefined);
        if (!shown) {
            return;
        }
        // Ignore the responses for municipalities no longer selected
        let current = true;
        Promise.all(
            municipalityCodes.map((code) =>
                request<FeatureCollection>('rqa.removedAddresses', code)
            )
        )
            .then((found) => {
                if (current) {
                    setAddresses({
                        type: 'FeatureCollection',
                        features: found.flatMap(({ features }) => features),
                    });
                }
            })
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [shown, codesKey, onError]);

    return (
        <>
            <MapToggleControl
                className="removed-rqa-addresses-control"
                icon="clock-rotate-left"
                title={t(shown ? 'removedRqaAddresses.hide' : 'removedRqaAddresses.show')}
                active={shown}
                onChange={setShown}
            />
            <AddressPoints
                id={REMOVED_RQA_ADDRESSES_ID}
                color="#fff"
                strokeColor={ADDRESS_COLORS.rqa}
                strokeWidth={2}
                addresses={addresses}
                label="etiquette"
            />
        </>
    );
};

export default RemovedRqaAddresses;
