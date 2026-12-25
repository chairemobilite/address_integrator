import type { Feature, FeatureCollection } from 'geojson';

import { osmTagCorrections } from './osmTagCorrections.js';
import type { OtherOsmElement } from './osmAddressStatus.js';
import { hasOtherValue, STATUSES_WITH_OWN_OSM_ADDRESS } from './otherValueAddresses.js';

/** Missing address tags of an OSM element, the ones sent to add (`MissingAddressTags` in
 * rust/backend/src/db/openstreetmap/address_tags.rs) */
export type MissingAddressTags = {
    /** Type and id of the element, e.g. `node/12` */
    osmId: string;
    /** `addr:postcode` to add, null when it is not missing */
    postcode: string | null;
    /** `addr:city` to add, null when it is not missing */
    city: string | null;
    /** `addr:suburb` to add, null when it is not missing */
    suburb: string | null;
    /** `addr:borough` to add, null when it is not missing */
    borough: string | null;
};

/** Missing tags of an OSM element, with its combined addresses as shown (e.g. `12 Chemin Head`) */
export type ElementToComplete = MissingAddressTags & {
    labels: string[];
    /** Its `addr:street`, when another OSM element with the address has it written another way: to check by hand */
    otherStreet: string | null;
};

/**
 * The other OSM elements with a combined address (`osm_autres_elements`), each one as the combined address with this
 * element as its OSM address, to complete: not the one accepted as it is by hand (`osm_force`)
 * @param feature Combined address
 */
const withOtherElements = (feature: Feature): Feature[] =>
    ((feature.properties?.osm_autres_elements ?? []) as OtherOsmElement[]).map((other) => ({
        ...feature,
        properties: { ...feature.properties, osm: 'a_completer', osm_force: null, ...other },
    }));

/**
 * OSM elements missing the `addr:postcode`, `addr:city`, `addr:suburb` or `addr:borough` of their combined addresses,
 * with the values to add (see `osmTagCorrections`): the OSM address of each one, and the other elements with the same
 * address, e.g. the points of interest behind its door. An element can have several addresses (`244;246`), its tags
 * being those of all of them: it is left out when they do not have the same values to add, or when one has no single
 * postal code. An element with another value than one of its addresses is an error to correct by hand (see
 * `hasOtherValue`): its other tags are not added either, the element perhaps being another address.
 * @param addresses Combined addresses
 * @returns The elements, and the number of those left out, without the errors
 */
export const elementsToComplete = (
    addresses: FeatureCollection | undefined
): { elements: ElementToComplete[]; leftOut: number } => {
    const byElement = new Map<string, Feature[]>();
    const combined = addresses?.features ?? [];
    for (const feature of [...combined, ...combined.flatMap(withOtherElements)]) {
        const osmId: string | undefined = feature.properties?.osm_id;
        if (osmId && STATUSES_WITH_OWN_OSM_ADDRESS.includes(feature.properties?.osm)) {
            byElement.set(osmId, [...(byElement.get(osmId) ?? []), feature]);
        }
    }
    const elements: ElementToComplete[] = [];
    let leftOut = 0;
    for (const [osmId, features] of byElement) {
        if (features.some(hasOtherValue)) {
            continue;
        }
        const corrected = features.map((feature) =>
            osmTagCorrections({ type: 'FeatureCollection', features: [feature] })
        );
        const tags = corrected.map(({ corrections }) => {
            const properties = corrections.features[0]?.properties;
            return {
                postcode: (properties?.['addr:postcode'] as string | undefined) ?? null,
                city: (properties?.['addr:city'] as string | undefined) ?? null,
                suburb: (properties?.['addr:suburb'] as string | undefined) ?? null,
                borough: (properties?.['addr:borough'] as string | undefined) ?? null,
            };
        });
        const [{ postcode, city, suburb, borough }] = tags;
        if (
            corrected.some(({ skipped }) => skipped > 0) ||
            tags.some(
                (other) =>
                    other.postcode !== postcode ||
                    other.city !== city ||
                    other.suburb !== suburb ||
                    other.borough !== borough
            )
        ) {
            leftOut++;
        } else if ([postcode, city, suburb, borough].some((tag) => tag !== null)) {
            const labels = features.map(
                ({ properties }) => `${properties?.etiquette} ${properties?.odonyme}`
            );
            const otherStreet: string | null =
                features.find(({ properties }) => properties?.addr_street)?.properties
                    ?.addr_street ?? null;
            elements.push({
                osmId,
                postcode,
                city,
                suburb,
                borough,
                labels: [...new Set(labels)],
                otherStreet,
            });
        }
    }
    return { elements, leftOut };
};
