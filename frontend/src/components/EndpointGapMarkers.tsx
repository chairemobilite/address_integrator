import React from 'react';
import { Source, Layer, Popup } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { describeEndpointGap, type EndpointGap } from './EndpointGaps.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';

/** Colors of the RQRR road segments and OSM streets layers, darker so the markers stand out */
const SOURCE_COLORS = { rqrr: '#0078d4', osm: '#e65100' };

/**
 * Map markers of the selected endpoint gap: the street end, the nearest end of the same street in the other
 * source (or its closest point when that end is far), each in the color of its source, a dashed line between them
 * and a popup describing the gap
 * @param props.gap Selected gap, nothing is drawn when undefined
 */
const EndpointGapMarkers: React.FC<{ gap?: EndpointGap }> = ({ gap }) => {
    const data: FeatureCollection = React.useMemo(() => {
        if (!gap) {
            return EMPTY_FEATURE_COLLECTION;
        }
        const other = gap.source === 'rqrr' ? 'osm' : 'rqrr';
        return {
            type: 'FeatureCollection',
            features: [
                {
                    type: 'Feature',
                    geometry: { type: 'LineString', coordinates: [gap.end, gap.other_point] },
                    properties: {},
                },
                {
                    type: 'Feature',
                    geometry: { type: 'Point', coordinates: gap.end },
                    properties: { color: SOURCE_COLORS[gap.source] },
                },
                {
                    type: 'Feature',
                    geometry: { type: 'Point', coordinates: gap.other_point },
                    properties: { color: SOURCE_COLORS[other] },
                },
            ],
        };
    }, [gap]);

    return (
        <>
            {gap && (
                <Popup
                    longitude={gap.end[0]}
                    latitude={gap.end[1]}
                    anchor="bottom"
                    offset={12}
                    closeButton={false}
                >
                    {describeEndpointGap(gap)}
                </Popup>
            )}
            <Source id="endpoint-gap" type="geojson" data={data}>
                <Layer
                    id="endpoint-gap-line"
                    type="line"
                    filter={['==', ['geometry-type'], 'LineString']}
                    paint={{ 'line-color': '#333', 'line-width': 2, 'line-dasharray': [2, 2] }}
                />
                <Layer
                    id="endpoint-gap-ends"
                    type="circle"
                    filter={['==', ['geometry-type'], 'Point']}
                    paint={{
                        'circle-radius': 7,
                        'circle-color': ['get', 'color'],
                        'circle-stroke-color': '#fff',
                        'circle-stroke-width': 2,
                    }}
                />
            </Source>
        </>
    );
};

export default EndpointGapMarkers;
