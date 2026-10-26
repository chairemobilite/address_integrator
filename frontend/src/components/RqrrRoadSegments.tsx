import React from 'react';
import { Source, Layer, useMap } from 'react-map-gl/maplibre';
import type { ExpressionSpecification, MapLayerMouseEvent } from 'maplibre-gl';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import AnimatedArrowPaths from './AnimatedArrowPaths.js';
import { highlightedSegments } from './highlightedSegments.js';

/**
 * Line width growing with the zoom
 * @param z10 Width in pixels at zoom 10
 * @param z16 Width in pixels at zoom 16
 */
const widthByZoom = (z10: number, z16: number): ExpressionSpecification => [
    'interpolate',
    ['exponential', 1.5],
    ['zoom'],
    10,
    z10,
    16,
    z16,
];

/** Widest visible layer, used to click on the segments */
const CLICK_LAYER = 'rqrr-road-segments-casing';

type Props = {
    municipalityCodes: number[];
    /** Id of the highlighted segment */
    selectedId?: number;
    /** Clicking a segment calls `onClick` with its id */
    clickable: boolean;
    onClick: (id: number) => void;
    onError: (message: string) => void;
};

/**
 * Road segments of the RQRR (Référentiel québécois du réseau routier) in the selected municipalities: light
 * blue lines with a white casing and a black drop shadow. The selected segment and the related ones (see
 * `highlightedSegments`) are highlighted with arrows moving in their traffic direction.
 * Must be a child of the react-map-gl `Map`.
 */
const RqrrRoadSegments: React.FC<Props> = ({
    municipalityCodes,
    selectedId,
    clickable,
    onClick,
    onError,
}) => {
    const { current: map } = useMap();
    const [segments, setSegments] = React.useState<FeatureCollection>();
    // Stable dependency: the array itself is new at each render of the parent
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => {
        if (municipalityCodes.length === 0) {
            setSegments(undefined);
            return;
        }
        // Ignore responses of selections replaced by a newer one
        let current = true;
        request<FeatureCollection>('rqrr.roadSegments', municipalityCodes)
            .then((found) => current && setSegments(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [codesKey, onError]);

    React.useEffect(() => {
        if (!map || !clickable) {
            return;
        }
        const click = (e: MapLayerMouseEvent) => {
            const id = e.features?.[0]?.id;
            if (typeof id === 'number') {
                onClick(id);
            }
        };
        map.on('click', CLICK_LAYER, click);
        return () => {
            map.off('click', CLICK_LAYER, click);
        };
    }, [map, clickable, onClick]);

    const highlighted = React.useMemo(
        () => highlightedSegments(segments?.features ?? [], selectedId),
        [segments, selectedId]
    );

    if (!segments) {
        return null;
    }
    return (
        <>
            <Source id="rqrr-road-segments" type="geojson" data={segments}>
                <Layer
                    id="rqrr-road-segments-shadow"
                    type="line"
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{
                        'line-color': '#000',
                        'line-opacity': 0.5,
                        'line-width': widthByZoom(4, 12),
                        'line-blur': 2,
                        'line-translate': [1, 1],
                    }}
                />
                <Layer
                    id={CLICK_LAYER}
                    type="line"
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-color': '#fff', 'line-width': widthByZoom(3, 10) }}
                />
                <Layer
                    id="rqrr-road-segments-line"
                    type="line"
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-color': '#8ec9ff', 'line-width': widthByZoom(1.5, 6) }}
                />
            </Source>
            <AnimatedArrowPaths
                id="rqrr-road-segments-highlighted"
                features={highlighted}
                widthPx={8}
                arrowDarkness={0.25}
            />
        </>
    );
};

export default RqrrRoadSegments;
