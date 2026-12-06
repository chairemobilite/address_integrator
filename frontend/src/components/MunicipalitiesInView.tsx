import React from 'react';
import { Source, Layer, useMap } from 'react-map-gl/maplibre';
import type { MapLayerMouseEvent } from 'maplibre-gl';
import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import type { Municipality } from './MunicipalitySearch.js';

/** Minimum zoom to show and select municipalities on the map, same as `MIN_IN_BOUNDS_ZOOM` in the api-server */
export const MIN_MUNICIPALITIES_ZOOM = 8;

const FILL_LAYER = 'municipalities-in-view-fill';

type Props = {
    /** Clicking a municipality calls `onClick`, with `shift` true for a shift-click */
    selectable: boolean;
    onClick: (municipality: Municipality, shift: boolean) => void;
    onError: (message: string) => void;
};

/**
 * Dark grey boundaries of the municipalities in the map view, reloaded after each move. Nothing is loaded
 * below `MIN_MUNICIPALITIES_ZOOM`. Must be a child of the react-map-gl `Map`.
 */
const MunicipalitiesInView: React.FC<Props> = ({ selectable, onClick, onError }) => {
    const { current: map } = useMap();
    const [municipalities, setMunicipalities] = React.useState<FeatureCollection>();

    React.useEffect(() => {
        if (!map) {
            return;
        }
        // Ignore responses of views replaced by a newer one
        let lastRequest = 0;
        const load = () => {
            // Also below the minimum zoom: the response of a previous view is then ignored
            const requestId = ++lastRequest;
            const zoom = map.getZoom();
            if (zoom < MIN_MUNICIPALITIES_ZOOM) {
                setMunicipalities(undefined);
                return;
            }
            const bounds = map.getBounds();
            request<FeatureCollection>('municipalities.inBounds', {
                bounds: [bounds.getWest(), bounds.getSouth(), bounds.getEast(), bounds.getNorth()],
                zoom,
            })
                .then((found) => requestId === lastRequest && setMunicipalities(found))
                .catch((e: Error) => onError(e.message));
        };
        load();
        map.on('moveend', load);
        return () => {
            map.off('moveend', load);
        };
    }, [map, onError]);

    React.useEffect(() => {
        if (!map || !selectable) {
            return;
        }
        const click = (e: MapLayerMouseEvent) => {
            const properties = e.features?.[0]?.properties;
            if (properties) {
                const { id, code_int, name } = properties;
                onClick({ id, code_int, name }, e.originalEvent.shiftKey);
            }
        };
        const canvas = map.getCanvas();
        canvas.style.cursor = 'pointer';
        map.on('click', FILL_LAYER, click);
        return () => {
            map.off('click', FILL_LAYER, click);
            canvas.style.cursor = '';
        };
    }, [map, selectable, onClick]);

    return (
        <Source
            id="municipalities-in-view"
            type="geojson"
            data={municipalities ?? EMPTY_FEATURE_COLLECTION}
        >
            {/* The fill is also needed to click inside the municipalities */}
            <Layer
                id={FILL_LAYER}
                type="fill"
                paint={{ 'fill-color': '#444', 'fill-opacity': 0.15 }}
            />
            <Layer
                id="municipalities-in-view-outline"
                type="line"
                paint={{ 'line-color': '#333', 'line-width': 2 }}
            />
        </Source>
    );
};

export default MunicipalitiesInView;
