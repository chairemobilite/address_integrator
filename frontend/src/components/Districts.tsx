import React from 'react';
import { Source, Layer, useMap } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { LABEL_FONT } from '../config/baseMapLayers.js';
import { RQRR_SHADOW_LAYER } from './RqrrRoadSegments.js';

/** Colors of the boundaries and names, on a light and on a dark basemap */
const COLORS = { light: '#7b1fa2', dark: '#e1bee7' };

type Props = {
    municipalityCodes: number[];
    /** Whether the districts are also drawn over the layers mounted before them, ex: the layer dimming the map */
    onTop: boolean;
    /** Whether the basemap is dark: the boundaries and names are then light */
    dark: boolean;
    onError: (message: string) => void;
};

/**
 * Districts (ex: former municipalities of Laval, often used as street discriminators) and arrondissements of the
 * selected municipalities: dashed boundaries with their name. Must be a child of the react-map-gl `Map`.
 */
const Districts: React.FC<Props> = ({ municipalityCodes, onTop, dark, onError }) => {
    const { current: map } = useMap();
    const [districts, setDistricts] = React.useState<FeatureCollection>();
    // Stable dependency: the array itself is new at each render of the parent
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => {
        if (municipalityCodes.length === 0) {
            setDistricts(undefined);
            return;
        }
        // Ignore responses of selections replaced by a newer one
        let current = true;
        request<FeatureCollection>('municipalities.districts', municipalityCodes)
            .then((found) => current && setDistricts(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [codesKey, onError]);

    const color = dark ? COLORS.dark : COLORS.light;
    // An array, not a fragment: `Source` gives its id to its direct children only
    const layers = (id: string, beforeId?: string) => [
        <Layer
            key="outline"
            id={`${id}-outline`}
            beforeId={beforeId}
            type="line"
            paint={{ 'line-color': color, 'line-width': 2, 'line-dasharray': [3, 2] }}
        />,
        <Layer
            key="labels"
            id={`${id}-labels`}
            beforeId={beforeId}
            type="symbol"
            layout={{
                'text-field': ['get', 'name'],
                'text-font': LABEL_FONT,
                'text-size': 14,
            }}
            paint={{
                'text-color': color,
                'text-halo-color': dark ? '#000' : '#fff',
                'text-halo-width': 1.5,
            }}
        />,
    ];

    return (
        <Source id="districts" type="geojson" data={districts ?? EMPTY_FEATURE_COLLECTION}>
            {layers('districts', map?.getLayer(RQRR_SHADOW_LAYER) ? RQRR_SHADOW_LAYER : undefined)}
            {/* Added at the top of the map when mounted, so over the layers mounted before them */}
            {onTop && layers('districts-on-top')}
        </Source>
    );
};

export default Districts;
