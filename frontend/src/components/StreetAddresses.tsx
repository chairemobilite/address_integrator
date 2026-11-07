import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { ExpressionSpecification } from 'maplibre-gl';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { LABEL_FONT } from '../config/baseMapLayers.js';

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

/** Radius in pixels of the address points, growing with the zoom */
export const ADDRESS_POINT_RADIUS: ExpressionSpecification = [
    'interpolate',
    ['linear'],
    ['zoom'],
    12,
    2,
    18,
    4,
];

/**
 * Address points as small dots, with a very small label from zoom 16 when `label` is set. Must be a child of the
 * react-map-gl `Map`.
 * @param props.id Id of the map source, its layer id is followed by `-points`
 * @param props.color Color of the dots, or an expression of their properties
 * @param props.addresses Address points, none shown when undefined
 * @param props.label Property of the label of the points (e.g. `etiquette`), none when undefined
 * @param props.strokeColor Color of the outline of the dots, or an expression of their properties (white by default)
 * @param props.strokeWidth Width of the outline in pixels, or an expression of their properties (1 by default)
 * @param props.opacity Opacity of the fill of the dots, not of their outline, or an expression of their properties
 * (opaque by default)
 * @param props.radius Radius of the dots in pixels, an expression of the zoom (`ADDRESS_POINT_RADIUS` by default)
 */
export const AddressPoints = ({
    id,
    color,
    addresses,
    label,
    strokeColor = '#fff',
    strokeWidth = 1,
    opacity = 1,
    radius = ADDRESS_POINT_RADIUS,
}: {
    id: string;
    color: string | ExpressionSpecification;
    addresses?: FeatureCollection;
    label?: string;
    strokeColor?: string | ExpressionSpecification;
    strokeWidth?: number | ExpressionSpecification;
    opacity?: number | ExpressionSpecification;
    radius?: ExpressionSpecification;
}): React.JSX.Element => {
    return (
        <Source id={id} type="geojson" data={addresses ?? EMPTY_FEATURE_COLLECTION}>
            <Layer
                id={`${id}-points`}
                type="circle"
                paint={{
                    'circle-color': color,
                    'circle-opacity': opacity,
                    'circle-radius': radius,
                    'circle-stroke-color': strokeColor,
                    'circle-stroke-width': strokeWidth,
                }}
            />
            {label && (
                <Layer
                    id={`${id}-labels`}
                    type="symbol"
                    minzoom={16}
                    layout={{
                        'text-field': ['get', label],
                        'text-font': LABEL_FONT,
                        'text-size': 9,
                        'text-offset': [0, 0.9],
                        'text-anchor': 'top',
                    }}
                    paint={{
                        'text-color': '#222',
                        'text-halo-color': '#fff',
                        'text-halo-width': 1,
                    }}
                />
            )}
        </Source>
    );
};

export default StreetAddresses;
