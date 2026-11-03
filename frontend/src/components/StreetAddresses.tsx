import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { ExpressionSpecification } from 'maplibre-gl';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';

type Props = {
    /** Socket event returning the address points of the street, e.g. `rqa.streetAddresses` */
    event: string;
    /** Id of the map source, its layer id is followed by `-points` */
    id: string;
    color: string;
    /** Selected RQRR road segment or OSM street, none when nothing is selected */
    street?: { source: 'rqrr' | 'osm'; id: number };
    onError: (message: string) => void;
};

/**
 * Address points of the selected street in a source (see the `get_street_addresses_geojson` functions), as
 * small dots showing where the street really ends. Must be a child of the react-map-gl `Map`.
 */
const StreetAddresses: React.FC<Props> = ({ event, id, color, street, onError }) => {
    const [addresses, setAddresses] = React.useState<FeatureCollection>();

    React.useEffect(() => {
        setAddresses(undefined);
        if (!street) {
            return;
        }
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<FeatureCollection>(event, street)
            .then((found) => current && setAddresses(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [event, street?.source, street?.id, onError]);

    return <AddressPoints id={id} color={color} addresses={addresses} />;
};

/**
 * Address points as small dots. Must be a child of the react-map-gl `Map`.
 * @param props.id Id of the map source, its layer id is followed by `-points`
 * @param props.color Color of the dots, or an expression of their properties
 * @param props.addresses Address points, none shown when undefined
 */
export const AddressPoints = ({
    id,
    color,
    addresses,
}: {
    id: string;
    color: string | ExpressionSpecification;
    addresses?: FeatureCollection;
}): React.JSX.Element => {
    return (
        <Source id={id} type="geojson" data={addresses ?? EMPTY_FEATURE_COLLECTION}>
            <Layer
                id={`${id}-points`}
                type="circle"
                paint={{
                    'circle-color': color,
                    'circle-radius': ['interpolate', ['linear'], ['zoom'], 12, 2, 18, 4],
                    'circle-stroke-color': '#fff',
                    'circle-stroke-width': 1,
                }}
            />
        </Source>
    );
};

export default StreetAddresses;
