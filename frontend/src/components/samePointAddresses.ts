import type { Feature, FeatureCollection } from 'geojson';

/** Properties identifying an address of the address validation on the map: its unit, civic number, label and
 * whether it is combined */
const ADDRESS_KEYS = ['id_provinc', 'numero', 'etiquette', 'combinee'];

/**
 * Whether a map feature is the given address of the address validation (see `ADDRESS_KEYS`)
 * @param feature Feature of the addresses in the map view
 * @param address Properties of the address
 * @returns Whether they are the same address
 */
export const isSameAddress = (feature: Feature, address: Record<string, unknown>): boolean =>
    ADDRESS_KEYS.every((key) => feature.properties?.[key] === address[key]);

/**
 * Other addresses of the map view on the point of an address, e.g. the civic numbers of a property registry range
 * combined on the point of its unit: only the top one can be clicked on the map
 * @param addresses Addresses in the map view
 * @param address Properties of the address
 * @returns The properties of the other addresses on its point, empty when it is not in the view
 */
export const samePointAddresses = (
    addresses: FeatureCollection | undefined,
    address: Record<string, unknown>
): Record<string, unknown>[] => {
    const features = addresses?.features ?? [];
    const point = features.find((feature) => isSameAddress(feature, address))?.geometry;
    if (point?.type !== 'Point') {
        return [];
    }
    const [lon, lat] = point.coordinates;
    return features
        .filter(
            (feature) =>
                feature.geometry.type === 'Point' &&
                feature.geometry.coordinates[0] === lon &&
                feature.geometry.coordinates[1] === lat &&
                !isSameAddress(feature, address)
        )
        .map((feature) => feature.properties ?? {});
};

/**
 * A combined address with the other combined addresses on its point (see `samePointAddresses`), shown together
 * @param address Properties of the address, none when no address is selected
 * @param samePoint Other addresses on its point
 * @returns The address first, then the others when it is combined; empty without address
 */
export const combinedOnPoint = <T extends { combinee: boolean }>(
    address: T | undefined,
    samePoint: T[]
): T[] => {
    if (!address) {
        return [];
    }
    return [address, ...samePoint.filter((other) => address.combinee && other.combinee)];
};

/**
 * Addresses with the label of their point (`etiquette_point`): the labels (`etiquette`) of all the addresses on the
 * point, in numeric order, e.g. `35, 37` for the civic numbers of a property registry range on the point of its unit
 * @param addresses Address points
 * @returns The addresses with `etiquette_point`
 */
export const withPointLabels = (addresses: FeatureCollection): FeatureCollection => {
    const key = (feature: Feature) =>
        feature.geometry.type === 'Point' ? feature.geometry.coordinates.join(',') : '';
    const labels = new Map<string, string[]>();
    for (const feature of addresses.features) {
        labels.set(key(feature), [
            ...(labels.get(key(feature)) ?? []),
            String(feature.properties?.etiquette),
        ]);
    }
    return {
        ...addresses,
        features: addresses.features.map((feature) => ({
            ...feature,
            properties: {
                ...feature.properties,
                etiquette_point: [...new Set(labels.get(key(feature)))]
                    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
                    .join(', '),
            },
        })),
    };
};
