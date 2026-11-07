import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { MATCHED_ADDRESS_COLORS } from './addressColors.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/**
 * RQA points of the clicked matched address, with a dashed line from each to the property registry point, and a pale
 * orange dashed line to its OSM addresses (their points are on the map), from its RQA point without property registry
 * unit. Must be a child of the react-map-gl `Map`.
 * @param props.rows Rows of the sources of the address (see `useMatchedAddressSources`), none shown when undefined
 */
const MatchedAddressLinks = ({ rows }: { rows?: SourceRow[] }): React.JSX.Element => {
    const features: FeatureCollection = React.useMemo(() => {
        // The property registry point, or the RQA point of an address without property registry unit
        const prPoint = rows?.find((row) => row.source === 'pr')?.coordinates;
        const pr = prPoint ?? rows?.find((row) => row.source === 'rqa')?.coordinates;
        const linked = (rows ?? []).flatMap((row) =>
            ((row.source === 'rqa' && prPoint) || row.source === 'osm') && row.coordinates
                ? [{ source: row.source, point: row.coordinates }]
                : []
        );
        return {
            type: 'FeatureCollection',
            features: linked.flatMap(({ source, point }) => [
                {
                    type: 'Feature',
                    properties: { source },
                    geometry: { type: 'Point', coordinates: point },
                },
                ...(pr
                    ? [
                          {
                              type: 'Feature' as const,
                              properties: { source },
                              geometry: { type: 'LineString' as const, coordinates: [point, pr] },
                          },
                      ]
                    : []),
            ]),
        };
    }, [rows]);

    return (
        <Source
            id="matched-address-links"
            type="geojson"
            data={rows ? features : EMPTY_FEATURE_COLLECTION}
        >
            <Layer
                id="matched-address-links-lines"
                type="line"
                filter={['==', ['geometry-type'], 'LineString']}
                paint={{
                    'line-color': [
                        'match',
                        ['get', 'source'],
                        'osm',
                        MATCHED_ADDRESS_COLORS.osmOfClicked,
                        '#616161',
                    ],
                    'line-width': 1.5,
                    'line-dasharray': [3, 2],
                }}
            />
            <Layer
                id="matched-address-links-points"
                type="circle"
                filter={[
                    'all',
                    ['==', ['geometry-type'], 'Point'],
                    ['==', ['get', 'source'], 'rqa'],
                ]}
                paint={{
                    'circle-color': MATCHED_ADDRESS_COLORS.rqaOfClicked,
                    'circle-radius': ['interpolate', ['linear'], ['zoom'], 12, 3, 18, 5],
                    'circle-stroke-color': '#fff',
                    'circle-stroke-width': 1,
                }}
            />
        </Source>
    );
};

export default MatchedAddressLinks;
