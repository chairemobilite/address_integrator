import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';

type Props = {
    /** Selected RQRR road segment or OSM street, none when nothing is selected */
    street?: { source: 'rqrr' | 'osm'; id: number };
    onError: (message: string) => void;
};

/**
 * RQA address points of the selected street (see `get_street_addresses_geojson`), as small dark dots showing
 * where the street really ends. Must be a child of the react-map-gl `Map`.
 */
const RqaStreetAddresses: React.FC<Props> = ({ street, onError }) => {
    const [addresses, setAddresses] = React.useState<FeatureCollection>();

    React.useEffect(() => {
        setAddresses(undefined);
        if (!street) {
            return;
        }
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<FeatureCollection>('rqa.streetAddresses', street)
            .then((found) => current && setAddresses(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [street?.source, street?.id, onError]);

    return (
        <Source
            id="rqa-street-addresses"
            type="geojson"
            data={addresses ?? EMPTY_FEATURE_COLLECTION}
        >
            <Layer
                id="rqa-street-addresses-points"
                type="circle"
                paint={{
                    'circle-color': '#4a148c',
                    'circle-radius': ['interpolate', ['linear'], ['zoom'], 12, 2, 18, 4],
                    'circle-stroke-color': '#fff',
                    'circle-stroke-width': 1,
                }}
            />
        </Source>
    );
};

export default RqaStreetAddresses;
