import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';

import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { MATCHED_ADDRESS_COLORS } from './addressColors.js';
import type { SourceRow } from './MatchedAddressAttributes.js';

/**
 * RQA points of the clicked matched address, with a dashed line from each to the property registry point.
 * Must be a child of the react-map-gl `Map`.
 * @param props.rows Rows of the sources of the address (see `useMatchedAddressSources`), none shown when undefined
 */
const MatchedAddressLinks = ({ rows }: { rows?: SourceRow[] }): React.JSX.Element => {
    const features: FeatureCollection = React.useMemo(() => {
        const pr = rows?.find((row) => row.source === 'pr')?.coordinates;
        const rqa = (rows ?? []).flatMap((row) =>
            row.source === 'rqa' && row.coordinates ? [row.coordinates] : []
        );
        return {
            type: 'FeatureCollection',
            features: rqa.flatMap((point) => [
                {
                    type: 'Feature',
                    properties: {},
                    geometry: { type: 'Point', coordinates: point },
                },
                ...(pr
                    ? [
                          {
                              type: 'Feature' as const,
                              properties: {},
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
                paint={{ 'line-color': '#616161', 'line-width': 1.5, 'line-dasharray': [3, 2] }}
            />
            <Layer
                id="matched-address-links-points"
                type="circle"
                filter={['==', ['geometry-type'], 'Point']}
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
