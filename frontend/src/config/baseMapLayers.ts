import type { StyleSpecification } from 'maplibre-gl';

/**
 * Basemap selectable in the map controls menu.
 * Outside `[minZoom, maxZoom]` (inclusive), the map falls back to OSM_BASEMAP.
 */
export type BaseMapLayer = {
    shortname: string;
    name: string;
    /** Remote MapLibre style URL or inline style */
    style: string | StyleSpecification;
    minZoom?: number;
    maxZoom?: number;
    /** Whether the basemap is dark: the layers dimming it are black instead of white */
    dark?: boolean;
};

const stadiaStyle = (name: string) => `https://tiles.stadiamaps.com/styles/${name}.json`;

/** Fonts of the Stadia styles, also given to the inline styles to show the labels of the layers (see `LABEL_FONT`) */
const GLYPHS = 'https://tiles.stadiamaps.com/fonts/{fontstack}/{range}.pbf';

/** Font of the labels of the layers, available in every basemap (see `GLYPHS`) */
export const LABEL_FONT = ['Stadia Regular'];

export const OSM_BASEMAP: BaseMapLayer = {
    shortname: 'osm',
    name: 'OpenStreetMap',
    style: {
        version: 8,
        glyphs: GLYPHS,
        sources: {
            osm: {
                type: 'raster',
                tiles: ['https://tile.openstreetmap.org/{z}/{x}/{y}.png'],
                tileSize: 256,
                maxzoom: 19,
                attribution: '© OpenStreetMap contributors',
            },
        },
        layers: [{ id: 'osm', type: 'raster', source: 'osm' }],
    },
};

export const BASE_MAP_LAYERS: BaseMapLayer[] = [
    OSM_BASEMAP,
    {
        shortname: 'stadia_alidade_smooth',
        name: 'Stadia Alidade Smooth',
        style: stadiaStyle('alidade_smooth'),
    },
    {
        shortname: 'stadia_alidade_smooth_dark',
        name: 'Stadia Alidade Smooth Dark',
        style: stadiaStyle('alidade_smooth_dark'),
        dark: true,
    },
    { shortname: 'stadia_outdoors', name: 'Stadia Outdoors', style: stadiaStyle('outdoors') },
    {
        shortname: 'stadia_stamen_terrain',
        name: 'Stadia Stamen Terrain',
        style: stadiaStyle('stamen_terrain'),
    },
    {
        shortname: 'stadia_stamen_toner',
        name: 'Stadia Stamen Toner',
        style: stadiaStyle('stamen_toner'),
    },
    {
        shortname: 'aerial',
        name: 'Imagerie aérienne (Québec)',
        minZoom: 8,
        maxZoom: 22,
        style: {
            version: 8,
            glyphs: GLYPHS,
            sources: {
                aerial: {
                    type: 'raster',
                    tiles: [
                        'https://servicesmatriciels.mern.gouv.qc.ca/erdas-iws/ogc/wmts/Imagerie_Continue/Imagerie_GQ/default/GoogleMapsCompatibleExt2:epsg:3857/{z}/{y}/{x}.jpg',
                    ],
                    tileSize: 256,
                    attribution: '© Gouvernement du Québec (MRNF)',
                },
            },
            layers: [{ id: 'aerial', type: 'raster', source: 'aerial' }],
        },
    },
];

/**
 * Whether the basemap can be displayed at this zoom level
 * @param layer Basemap to check
 * @param zoom Current map zoom
 */
export const isAvailableAtZoom = (layer: BaseMapLayer, zoom: number): boolean =>
    zoom >= (layer.minZoom ?? 0) && zoom <= (layer.maxZoom ?? Infinity);

/**
 * Basemap actually displayed: the selected one, or OSM when out of its zoom range
 * @param shortname Shortname of the selected basemap
 * @param zoom Current map zoom
 */
export const getDisplayedBaseMap = (shortname: string, zoom: number): BaseMapLayer => {
    const layer = BASE_MAP_LAYERS.find((l) => l.shortname === shortname) ?? OSM_BASEMAP;
    return isAvailableAtZoom(layer, zoom) ? layer : OSM_BASEMAP;
};
