import type { FeatureCollection } from 'geojson';

/**
 * Data of a GeoJSON source not loaded yet. Rendering the source before its data arrives adds its layers to the map
 * in the React render order, instead of the order in which the data of each source arrives.
 */
export const EMPTY_FEATURE_COLLECTION: FeatureCollection = {
    type: 'FeatureCollection',
    features: [],
};
