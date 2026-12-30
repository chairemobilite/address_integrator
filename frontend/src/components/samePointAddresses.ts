import type { Feature, FeatureCollection } from 'geojson';

import { worstOsmStatus } from './osmAddressStatus.js';

/** Properties identifying an address of the address validation on the map: its unit, its RQA address (the only
 * one of a RQA address without property registry address, which has no unit), civic number, label, street name
 * and whether it is combined */
const ADDRESS_KEYS = [
    'id_provinc',
    'identifiant_unique_adresse',
    'numero',
    'etiquette',
    'odonyme',
    'combinee',
];

/**
 * Whether a map feature is the given address of the address validation (see `ADDRESS_KEYS`). A property without
 * value (e.g. the unit of a RQA address without property registry address) is null in the addresses of the map
 * view and missing in an address clicked on the map, whose vector tiles do not keep the null properties: both are
 * the same.
 * @param feature Feature of the addresses in the map view
 * @param address Properties of the address
 * @returns Whether they are the same address
 */
export const isSameAddress = (
    feature: Pick<Feature, 'properties'>,
    address: Record<string, unknown>
): boolean =>
    ADDRESS_KEYS.every((key) => (feature.properties?.[key] ?? null) === (address[key] ?? null));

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
 * A combined address with the other combined addresses of its street on its point (see `samePointAddresses`), shown
 * together: a property registry unit can have addresses on several streets, all on its point
 * @param address Properties of the address, none when no address is selected
 * @param samePoint Other addresses on its point
 * @returns The address first, then the others when it is combined; empty without address
 */
export const combinedOnPoint = <T extends { combinee: boolean; odonyme: string }>(
    address: T | undefined,
    samePoint: T[]
): T[] => {
    if (!address) {
        return [];
    }
    return [
        address,
        ...samePoint.filter(
            (other) => address.combinee && other.combinee && other.odonyme === address.odonyme
        ),
    ];
};

/**
 * RQA ids of the other RQA addresses without property registry address (`not_in_pr`) on the point of one of them
 * with its civic number and street: the units of its civic number, each one a RQA address with its own decision
 * @param address Properties of the RQA address without property registry address
 * @param samePoint Other addresses on its point (see `samePointAddresses`)
 * @returns Their `identifiant_unique_adresse`
 */
export const otherUnitIds = <
    T extends {
        numero: number;
        odonyme: string;
        raison?: string;
        identifiant_unique_adresse?: string;
    },
>(
    address: T,
    samePoint: T[]
): string[] =>
    samePoint
        .filter(
            (other) =>
                other.raison === 'not_in_pr' &&
                other.numero === address.numero &&
                other.odonyme === address.odonyme
        )
        .flatMap((other) => other.identifiant_unique_adresse ?? []);

/**
 * Addresses with the properties of their point, for the addresses sharing a point (e.g. the civic numbers of a
 * property registry range on the point of its unit): its label (`etiquette_point`), the labels (`etiquette`) of all
 * its addresses in numeric order (e.g. `35, 37`), and its OSM status (`osm_point`), the worst one of its addresses
 * (see `OSM_STATUS_SEVERITY`), so that an address to correct is not hidden under another one
 * @param addresses Address points
 * @returns The addresses with `etiquette_point` and `osm_point`
 */
export const withPointProperties = (addresses: FeatureCollection): FeatureCollection => {
    const key = (feature: Feature) =>
        feature.geometry.type === 'Point' ? feature.geometry.coordinates.join(',') : '';
    const byPoint = new Map<string, Feature[]>();
    for (const feature of addresses.features) {
        byPoint.set(key(feature), [...(byPoint.get(key(feature)) ?? []), feature]);
    }
    return {
        ...addresses,
        features: addresses.features.map((feature) => {
            const onPoint = byPoint.get(key(feature)) ?? [];
            return {
                ...feature,
                properties: {
                    ...feature.properties,
                    etiquette_point: [
                        ...new Set(onPoint.map((f) => String(f.properties?.etiquette))),
                    ]
                        .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
                        .join(', '),
                    osm_point: worstOsmStatus(onPoint.map((f) => f.properties?.osm)),
                },
            };
        }),
    };
};
