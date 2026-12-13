import React from 'react';
import { Source, Layer, useMap } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';
import type { FilterSpecification } from 'maplibre-gl';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { widthByZoom } from '../map/widthByZoom.js';
import { STREET_CLICK_WIDTH } from '../map/streetClickWidth.js';
import { flaggedFeatures } from '../map/flaggedFeatures.js';
import AnimatedArrowPaths from './AnimatedArrowPaths.js';
import { highlightedSegments, segmentIdsNamed } from './highlightedSegments.js';
import { SELECTED_SHADOW } from '../map/selectedShadow.js';
import { OSM_STREETS_SHADOW_LAYER } from './OsmStreets.js';

/** Invisible layer wider than the lines, used to click on the segments */
export const RQRR_CLICK_LAYER = 'rqrr-road-segments-casing';
/** Lowest layer of the RQRR road segments, under which the districts are drawn */
export const RQRR_SHADOW_LAYER = 'rqrr-road-segments-shadow';

/** Light green of the segments of a combined street, lighter than the one of the OSM streets over them */
const COMBINED_COLOR = '#a5d6a7';

type Props = {
    municipalityCodes: number[];
    /** Id of the highlighted segment */
    selectedId?: number;
    /** Ids of the segments grouped with the selected one, highlighted too */
    groupIds: number[];
    /** Ids of the segments shown, e.g. those differing from OSM, all when undefined */
    visibleIds?: number[];
    /** Street names whose segments are shown too, e.g. those of the selected OSM street: its difference can be
     * the RQRR to correct, whose segments do not differ themselves when they lie along the OSM street */
    shownNames: string[];
    /** Ids of the segments not differing from OSM whose street is combined, drawn in green */
    combinedIds?: number[];
    /** Ids of the segments differing from OSM themselves: those of the street of the selected segment are
     * highlighted in red */
    highlightedDifferingIds?: number[];
    onError: (message: string) => void;
};

/**
 * Road segments of the RQRR (Référentiel québécois du réseau routier) in the selected municipalities: light
 * blue lines with a small drop shadow, light green when their street is combined, wider than the OSM streets drawn over them. The selected segment and the related ones (see
 * `highlightedSegments`) are highlighted with arrows moving in their traffic direction.
 * Must be a child of the react-map-gl `Map`.
 */
const RqrrRoadSegments: React.FC<Props> = ({
    municipalityCodes,
    selectedId,
    groupIds,
    visibleIds,
    shownNames,
    combinedIds,
    highlightedDifferingIds,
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
        () =>
            highlightedSegments(
                segments?.features ?? [],
                selectedId,
                groupIds,
                highlightedDifferingIds
            ),
        [segments, selectedId, groupIds, highlightedDifferingIds]
    );

    // The layers are added again in any order when the base map style changes (e.g. with the zoom), so the
    // segments are put under the OSM streets once these exist, re-rendering at each style change
    const { current: map } = useMap();
    const [, setStyleVersion] = React.useState(0);
    React.useEffect(() => {
        const update = () => setStyleVersion((version) => version + 1);
        map?.on('styledata', update);
        return () => {
            map?.off('styledata', update);
        };
    }, [map]);
    const beforeId = map?.getLayer(OSM_STREETS_SHADOW_LAYER) ? OSM_STREETS_SHADOW_LAYER : undefined;

    const data = React.useMemo(() => {
        const combined = flaggedFeatures(
            segments ?? EMPTY_FEATURE_COLLECTION,
            combinedIds ?? [],
            'combined'
        );
        return visibleIds
            ? flaggedFeatures(
                  combined,
                  [...visibleIds, ...segmentIdsNamed(combined.features, shownNames)],
                  'visible'
              )
            : combined;
    }, [segments, visibleIds, shownNames, combinedIds]);
    const filter: FilterSpecification = visibleIds ? ['boolean', ['get', 'visible'], false] : true;

    return (
        <>
            <Source id="rqrr-road-segments" type="geojson" data={data}>
                <Layer
                    id={RQRR_SHADOW_LAYER}
                    beforeId={beforeId}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{
                        'line-color': '#000',
                        'line-opacity': 0.2,
                        'line-width': widthByZoom(3.5, 12),
                        'line-blur': 1.5,
                        'line-translate': [1, 1],
                    }}
                />
                <Layer
                    id={RQRR_CLICK_LAYER}
                    beforeId={beforeId}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-opacity': 0, 'line-width': STREET_CLICK_WIDTH }}
                />
                <Layer
                    id="rqrr-road-segments-line"
                    beforeId={beforeId}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{
                        'line-color': [
                            'case',
                            ['boolean', ['get', 'combined'], false],
                            COMBINED_COLOR,
                            '#8ec9ff',
                        ],
                        'line-width': widthByZoom(2.5, 10),
                    }}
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
