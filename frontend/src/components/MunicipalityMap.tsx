import React from 'react';
import {
    Map,
    Source,
    Layer,
    NavigationControl,
    type MapRef,
    type ViewStateChangeEvent,
} from 'react-map-gl/maplibre';
import { LngLatBounds } from 'maplibre-gl';
import type { FeatureCollection, Geometry, Position } from 'geojson';
import 'maplibre-gl/dist/maplibre-gl.css';

import BaseMapControl from './BaseMapControl.js';
import { getDisplayedBaseMap } from '../config/baseMapLayers.js';

/** Initial view: Quebec province */
const INITIAL_VIEW = { longitude: -71.5, latitude: 47.5, zoom: 5 };

/**
 * Bounds of all the positions of (Multi)Polygons
 * @param geometries Municipality boundaries
 */
const getBounds = (geometries: Geometry[]): LngLatBounds => {
    const bounds = new LngLatBounds();
    geometries.forEach((geometry) => {
        let positions: Position[] = [];
        if (geometry.type === 'Polygon') {
            positions = geometry.coordinates.flat();
        } else if (geometry.type === 'MultiPolygon') {
            positions = geometry.coordinates.flat(2);
        }
        positions.forEach(([lng, lat]) => bounds.extend([lng, lat]));
    });
    return bounds;
};

type Props = { boundaries: Geometry[] };

/** Map showing the selected municipality boundaries, with the basemap selection menu */
const MunicipalityMap: React.FC<Props> = ({ boundaries }) => {
    const mapRef = React.useRef<MapRef>(null);
    const [baseMap, setBaseMap] = React.useState('osm');
    const [zoom, setZoom] = React.useState(INITIAL_VIEW.zoom);

    const selected: FeatureCollection = React.useMemo(
        () => ({
            type: 'FeatureCollection',
            features: boundaries.map((geometry) => ({ type: 'Feature', geometry, properties: {} })),
        }),
        [boundaries]
    );

    React.useEffect(() => {
        if (boundaries.length > 0) {
            mapRef.current?.fitBounds(getBounds(boundaries), { padding: 40 });
        }
    }, [boundaries.length]);

    return (
        <Map
            ref={mapRef}
            initialViewState={INITIAL_VIEW}
            mapStyle={getDisplayedBaseMap(baseMap, zoom).style}
            onZoom={(e: ViewStateChangeEvent) => setZoom(e.viewState.zoom)}
        >
            <NavigationControl position="top-right" />
            <BaseMapControl current={baseMap} zoom={zoom} onChange={setBaseMap} />
            {boundaries.length > 0 && (
                <Source id="municipality-boundary" type="geojson" data={selected}>
                    <Layer
                        id="municipality-fill"
                        type="fill"
                        paint={{ 'fill-color': '#0078d4', 'fill-opacity': 0.1 }}
                    />
                    <Layer
                        id="municipality-outline"
                        type="line"
                        paint={{ 'line-color': '#0078d4', 'line-width': 2 }}
                    />
                </Source>
            )}
        </Map>
    );
};

export default MunicipalityMap;
