import type { FeatureCollection } from 'geojson';

/**
 * Features with a boolean property telling whether their id is among `ids`, to filter or color them with
 * `['get', property]`. A `['in', ['id'], ['literal', ids]]` expression reads the whole array for each
 * feature, too slow for the browser with the thousands of ids of a city.
 * @param collection Features whose `id` is compared
 * @param ids Ids of the features to flag
 * @param property Name of the boolean property to add
 * @returns New features, with the property set to true or false
 */
export const flaggedFeatures = (
    collection: FeatureCollection,
    ids: number[],
    property: string
): FeatureCollection => {
    const flagged = new Set(ids);
    return {
        ...collection,
        features: collection.features.map((feature) => ({
            ...feature,
            properties: { ...feature.properties, [property]: flagged.has(feature.id as number) },
        })),
    };
};
