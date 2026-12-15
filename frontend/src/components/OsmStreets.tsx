import React from 'react';
import { Source, Layer } from 'react-map-gl/maplibre';
import type { FeatureCollection } from 'geojson';
import type { ExpressionSpecification } from 'maplibre-gl';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import { widthByZoom } from '../map/widthByZoom.js';
import { STREET_CLICK_WIDTH } from '../map/streetClickWidth.js';
import { flaggedFeatures } from '../map/flaggedFeatures.js';
import AnimatedArrowPaths from './AnimatedArrowPaths.js';
import { names, osmHighlightedStreets } from './osmHighlightedStreets.js';
import { SELECTED_SHADOW } from '../map/selectedShadow.js';

/** Layer of the OSM streets lines, also used to click on them */
const OSM_STREETS_LAYER = 'osm-streets-line';
/** Invisible layer wider than the lines, used to click on the streets */
export const OSM_CLICK_LAYER = 'osm-streets-casing';
/** Lowest layer of the OSM streets, under which the RQRR road segments are drawn */
export const OSM_STREETS_SHADOW_LAYER = 'osm-streets-shadow';

/** Whether the street differs from RQRR, or its street is not combined or combined with an error (see
 * `flaggedFeatures`) */
const IS_DIFFERING: ExpressionSpecification = ['boolean', ['get', 'differing'], false];
/** Whether the street differs from RQRR itself (see `flaggedFeatures`) */
const IS_DIFFERING_ITSELF: ExpressionSpecification = ['boolean', ['get', 'differingItself'], false];
/** Blue of the streets not differing themselves, whose street is not combined or combined with an error */
const STREET_TO_COMBINE_COLOR = '#0000ff';
/** Whether the street does not differ and its street is combined (see `flaggedFeatures`) */
const IS_COMBINED: ExpressionSpecification = ['boolean', ['get', 'combined'], false];
/** Green of the combined streets, darker than the one of the RQRR road segments under them */
const COMBINED_COLOR = '#43a047';
const COLOR: ExpressionSpecification = [
    'case',
    IS_DIFFERING_ITSELF,
    '#e53935',
    IS_DIFFERING,
    STREET_TO_COMBINE_COLOR,
    IS_COMBINED,
    COMBINED_COLOR,
    '#ffa726',
];

type Props = {
    municipalityCodes: number[];
    /** Changed after each OSM streets download, to fetch the streets again */
    version: number;
    /** Id of the highlighted street */
    selectedId?: number;
    /** Ids of the streets grouped with the selected one, highlighted too */
    groupIds: number[];
    /** Ids of the streets differing from RQRR, or whose street is not combined or combined with an error:
     * something must be corrected. Drawn in blue, in red for those of `highlightedDifferingIds` */
    differingIds?: number[];
    /** Ids of the streets not differing whose street is combined, drawn in green: nothing is left to do */
    combinedIds?: number[];
    /** Ids of the streets differing from RQRR themselves, without those only of a street not combined: drawn
     * in red, and those with the name of the selected street are highlighted in red */
    highlightedDifferingIds?: number[];
    /** Whether only the differing streets are shown */
    differingOnly?: boolean;
    /** Called with the names of the selected street (see `names`), none without selected street */
    onSelectedNames: (names: string[]) => void;
    onError: (message: string) => void;
};

/**
 * OSM streets of the selected municipalities, downloaded with the OSM button: orange lines with a small drop shadow,
 * red when they differ from RQRR, blue when only their street is left to combine, green when their street is combined, thinner than the RQRR road segments and drawn over them. The selected street and the streets with the same name are highlighted with
 * arrows moving in the OSM way direction.
 * Must be a child of the react-map-gl `Map`.
 */
const OsmStreets: React.FC<Props> = ({
    municipalityCodes,
    version,
    selectedId,
    groupIds,
    differingIds,
    combinedIds,
    highlightedDifferingIds,
    differingOnly = false,
    onSelectedNames,
    onError,
}) => {
    const [streets, setStreets] = React.useState<FeatureCollection>();
    // Stable dependency: the array itself is new at each render of the parent
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => {
        if (municipalityCodes.length === 0) {
            setStreets(undefined);
            return;
        }
        // Ignore responses of selections replaced by a newer one
        let current = true;
        request<FeatureCollection>('osm.streets', municipalityCodes)
            .then((found) => current && setStreets(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [codesKey, version, onError]);

    const highlighted = React.useMemo(
        () =>
            osmHighlightedStreets(
                streets?.features ?? [],
                selectedId,
                groupIds,
                highlightedDifferingIds
            ),
        [streets, selectedId, groupIds, highlightedDifferingIds]
    );

    React.useEffect(() => {
        const selected = streets?.features.find((street) => street.id === selectedId);
        onSelectedNames(selected ? names(selected.properties) : []);
    }, [streets, selectedId, onSelectedNames]);

    const data = React.useMemo(
        () =>
            flaggedFeatures(
                flaggedFeatures(
                    flaggedFeatures(
                        streets ?? EMPTY_FEATURE_COLLECTION,
                        differingIds ?? [],
                        'differing'
                    ),
                    highlightedDifferingIds ?? [],
                    'differingItself'
                ),
                combinedIds ?? [],
                'combined'
            ),
        [streets, differingIds, highlightedDifferingIds, combinedIds]
    );

    // All the streets until the differing ones are known
    const filter = differingOnly && differingIds ? IS_DIFFERING : true;

    return (
        <>
            <Source id="osm-streets" type="geojson" data={data}>
                <Layer
                    id={OSM_STREETS_SHADOW_LAYER}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{
                        'line-color': '#000',
                        'line-opacity': 0.2,
                        'line-width': widthByZoom(1.5, 3.5),
                        'line-blur': 1.5,
                        'line-translate': [1, 1],
                    }}
                />
                <Layer
                    id={OSM_STREETS_LAYER}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-color': COLOR, 'line-width': widthByZoom(0.75, 2) }}
                />
                <Layer
                    id={OSM_CLICK_LAYER}
                    type="line"
                    filter={filter}
                    layout={{ 'line-cap': 'round', 'line-join': 'round' }}
                    paint={{ 'line-opacity': 0, 'line-width': STREET_CLICK_WIDTH }}
                />
            </Source>
            <AnimatedArrowPaths
                id="osm-streets-highlighted"
                features={highlighted}
                widthPx={6}
                halo={SELECTED_SHADOW}
                arrowDarkness={0.25}
            />
        </>
    );
};

export default OsmStreets;
