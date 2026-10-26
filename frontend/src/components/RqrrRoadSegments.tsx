import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';
import type { FilterSpecification } from 'maplibre-gl';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { widthByZoom } from '../map/widthByZoom.js';
import AnimatedArrowPaths from './AnimatedArrowPaths.js';
import { highlightedSegments } from './highlightedSegments.js';
import { SELECTED_SHADOW } from '../map/selectedShadow.js';

/** Invisible layer wider than the lines, used to click on the segments */
export const RQRR_CLICK_LAYER = 'rqrr-road-segments-casing';

type Props = {
    municipalityCodes: number[];
    /** Id of the highlighted segment */
    selectedId?: number;
    /** Ids of the segments shown, e.g. those differing from OSM, all when undefined */
    visibleIds?: number[];
    onError: (message: string) => void;
};

/**
 * Road segments of the RQRR (Référentiel québécois du réseau routier) in the selected municipalities: light
 * blue lines with a small drop shadow, wider than the OSM streets drawn over them. The selected segment and the related ones (see
 * `highlightedSegments`) are highlighted with arrows moving in their traffic direction.
 * Must be a child of the react-map-gl `Map`.
 */
const RqrrRoadSegments: React.FC<Props> = ({
    municipalityCodes,
    selectedId,
    visibleIds,
    onError,
}) => {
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

    const highlighted = React.useMemo(
        () => highlightedSegments(segments?.features ?? [], selectedId),
        [segments, selectedId]
    );

    const filter: FilterSpecification = React.useMemo(
        () => (visibleIds ? ['in', ['id'], ['literal', visibleIds]] : true),
        [visibleIds]
    );

    return (
        <>
            <Source
                id="rqrr-road-segments"
                type="geojson"
                data={segments ?? EMPTY_FEATURE_COLLECTION}
            >
                <Layer
                    id="rqrr-road-segments-shadow"
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{
                        'line-color': '#000',
                        'line-opacity': 0.35,
                        'line-width': widthByZoom(2.5, 8),
                        'line-blur': 1.5,
                        'line-translate': [1, 1],
                    }}
                />
                <Layer
                    id={RQRR_CLICK_LAYER}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-opacity': 0, 'line-width': widthByZoom(3, 10) }}
                />
                <Layer
                    id="rqrr-road-segments-line"
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-color': '#8ec9ff', 'line-width': widthByZoom(1.5, 6) }}
                />
            </Source>
            <AnimatedArrowPaths
                id="rqrr-road-segments-highlighted"
                features={highlighted}
                widthPx={8}
                halo={SELECTED_SHADOW}
                arrowDarkness={0.25}
            />
        </>
    );
};

export default RqrrRoadSegments;
