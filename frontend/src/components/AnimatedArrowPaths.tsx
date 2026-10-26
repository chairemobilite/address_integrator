import React from 'react';
import { useMap } from 'react-map-gl/maplibre';
import type { Feature } from 'geojson';

import AnimatedArrowPathLayer, {
    type PathHalo,
} from '../map/customLayers/AnimatedArrowPathLayer.js';

type Props = {
    /** Unique layer id in the map style */
    id: string;
    /**
     * LineString features, drawn in order, with a `color` property (`#rrggbb` or `#rrggbbaa`) and an optional
     * `arrows` property, `false` to draw a darker plain color instead of arrows
     */
    features: Feature[];
    /** Line width in CSS pixels from zoom 12, narrower below */
    widthPx?: number;
    halo?: PathHalo;
    /** Darkest mix of black in the arrows, from 0 (no black) to 1 */
    arrowDarkness?: number;
};

/**
 * Lines with arrows moving in their direction, drawn by WebGL shaders on top of the other layers of the map. Must
 * be a child of the react-map-gl `Map`.
 */
const AnimatedArrowPaths: React.FC<Props> = ({ id, features, widthPx, halo, arrowDarkness }) => {
    const { current: mapRef } = useMap();
    // The options are only read when the layer is created
    const layer = React.useMemo(
        () => new AnimatedArrowPathLayer({ id, widthPx, halo, arrowDarkness }),
        [id]
    );

    // A basemap change replaces the style and drops the custom layers, so the layer is added again
    React.useEffect(() => {
        const map = mapRef?.getMap();
        if (!map) {
            return;
        }
        const addLayer = () => {
            if (!map.getLayer(id)) {
                map.addLayer(layer);
            }
        };
        // isStyleLoaded() stays false while tiles load, but addLayer only needs the style itself to be loaded:
        // try now, and when the style is not loaded yet, its style.load event adds the layer
        try {
            addLayer();
        } catch {
            // Style not loaded yet
        }
        // Layers added later by react-map-gl go above, so the layer is moved back on top. Other custom layers, like
        // other arrow paths, may stay above: moving above them too would make them move back endlessly.
        const keepOnTop = () => {
            const order = map.getLayersOrder();
            const above = order.slice(order.indexOf(id) + 1);
            if (
                map.getLayer(id) &&
                above.some((layerId) => map.getLayer(layerId)?.type !== 'custom')
            ) {
                map.moveLayer(id);
            }
        };
        map.on('style.load', addLayer);
        map.on('styledata', keepOnTop);
        return () => {
            map.off('style.load', addLayer);
            map.off('styledata', keepOnTop);
            if (map.getLayer(id)) {
                map.removeLayer(id);
            }
        };
    }, [mapRef, layer, id]);

    React.useEffect(() => {
        layer.setData(features);
    }, [layer, features]);

    return null;
};

export default AnimatedArrowPaths;
