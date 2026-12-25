import type { Feature, FeatureCollection, Point } from 'geojson';

import type { OsmAddressStatus } from './osmAddressStatus.js';

/** OSM statuses of a combined address on an OSM address which is its own: on its point, or farther. The one of
 * another section can be another address. */
export const STATUSES_WITH_OWN_OSM_ADDRESS: OsmAddressStatus['osm'][] = [
    'a_completer',
    'a_corriger',
];

/**
 * Whether the OSM address of a combined address has another postal code, city, former municipality or borough
 * (`osm_code_postal`, `osm_ville`, `osm_ancienne_municipalite`, `osm_arrondissement`): an error to correct by hand.
 * An OSM address accepted as it is by hand (`osm_force`) is not an error, even with missing tags to add.
 * @param feature Combined address (see `get_matched_addresses_geojson`)
 */
export const hasOtherValue = ({ properties }: Feature): boolean =>
    STATUSES_WITH_OWN_OSM_ADDRESS.includes(properties?.osm) &&
    !properties?.osm_force &&
    !!(
        properties?.osm_code_postal ||
        properties?.osm_ville ||
        properties?.osm_ancienne_municipalite ||
        properties?.osm_arrondissement
    );

/**
 * Combined point addresses of the municipality whose OSM address has another postal code, city, former municipality
 * or borough (see `hasOtherValue`), by street and civic number
 * @param addresses Combined addresses
 * @param municipalityCode Code of the municipality
 */
export const otherValueAddresses = (
    addresses: FeatureCollection | undefined,
    municipalityCode: number
): Feature<Point>[] => {
    const label = ({ properties }: Feature<Point>) =>
        `${properties?.odonyme} ${properties?.etiquette}`;
    return (addresses?.features ?? [])
        .filter(
            (feature): feature is Feature<Point> =>
                hasOtherValue(feature) &&
                feature.properties?.code === municipalityCode &&
                feature.geometry.type === 'Point'
        )
        .sort((a, b) => label(a).localeCompare(label(b), 'fr', { numeric: true }));
};
