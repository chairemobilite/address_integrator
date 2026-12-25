import type { Feature, FeatureCollection } from 'geojson';

/**
 * Addresses whose point is shown on the map. The api-server also gives those with a property registry unit in the
 * view and their point outside it, e.g. on their OSM address.
 * @param addresses Addresses loaded for a map view, with its bounds as `bbox` (`[west, south, east, north]`)
 * @returns Those within these bounds, none without `bbox`
 */
export const addressesInView = (addresses: FeatureCollection): FeatureCollection => {
    if (!addresses.bbox) {
        return { ...addresses, features: [] };
    }
    const [west, south, east, north] = addresses.bbox;
    const isInView = ({ geometry }: Feature) => {
        if (geometry.type !== 'Point') {
            return false;
        }
        const [longitude, latitude] = geometry.coordinates;
        return longitude >= west && longitude <= east && latitude >= south && latitude <= north;
    };
    return { ...addresses, features: addresses.features.filter(isInView) };
};
