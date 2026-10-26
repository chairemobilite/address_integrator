import React from 'react';
import { Source, Layer, Popup } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { describeEndpointGap, type EndpointGap } from './EndpointGaps.js';
import { request } from '../socket.js';

/** Colors of the RQRR road segments and OSM streets layers, darker so the markers stand out */
const SOURCE_COLORS = { rqrr: '#0078d4', osm: '#e65100' };

type Props = {
    /** Selected RQRR road segment or OSM street, none when nothing is selected */
    street?: { source: 'rqrr' | 'osm'; id: number };
    /** Changes after each OSM streets download, to compare again */
    osmStreetsVersion: unknown;
    onError: (message: string) => void;
};

/**
 * Map markers of the ends of the selected street differing between RQRR and OSM (see `get_endpoint_gaps`): for
 * each, the street end, the nearest end of the same street in the other source (or its closest point when that
 * end is far), each in the color of its source, a dashed line between them and a popup describing the gap.
 * Must be a child of the react-map-gl `Map`.
 */
const EndpointGapMarkers: React.FC<Props> = ({ street, osmStreetsVersion, onError }) => {
    const [gaps, setGaps] = React.useState<EndpointGap[]>([]);

    React.useEffect(() => {
        setGaps([]);
        if (!street) {
            return;
        }
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<EndpointGap[]>('rqrr.osmEndpointGaps', street)
            .then((found) => current && setGaps(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [street?.source, street?.id, osmStreetsVersion, onError]);

    const data: FeatureCollection = React.useMemo(
        () => ({
            type: 'FeatureCollection',
            features: gaps.flatMap((gap) => [
                {
                    type: 'Feature' as const,
                    geometry: {
                        type: 'LineString' as const,
                        coordinates: [gap.end, gap.other_point],
                    },
                    properties: {},
                },
                {
                    type: 'Feature' as const,
                    geometry: { type: 'Point' as const, coordinates: gap.end },
                    properties: { color: SOURCE_COLORS[gap.source] },
                },
                {
                    type: 'Feature' as const,
                    geometry: { type: 'Point' as const, coordinates: gap.other_point },
                    properties: { color: SOURCE_COLORS[gap.source === 'rqrr' ? 'osm' : 'rqrr'] },
                },
            ]),
        }),
        [gaps]
    );

    return (
        <>
            {gaps.map((gap) => (
                <Popup
                    key={`${gap.source}${gap.end.join(',')}`}
                    longitude={gap.end[0]}
                    latitude={gap.end[1]}
                    anchor="bottom"
                    offset={12}
                    closeButton={false}
                    closeOnClick={false}
                >
                    {describeEndpointGap(gap)}
                </Popup>
            ))}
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
