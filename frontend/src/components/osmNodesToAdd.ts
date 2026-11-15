import { distance } from '@turf/turf';
import type { Feature, FeatureCollection, Point } from 'geojson';

/** Largest distance, in metres, between the points of the same address to add a single node, as the tolerance of
 * a combined address on its OSM address (`MAX_OSM_DISTANCE_M` in matched_addresses/osm.rs); farther, the points are
 * of distinct properties of the property registry with the same address, to validate by hand */
const MAX_SAME_POINT_M = 3;

/** Longest value of an OSM tag, in characters (limit of the OSM API): a longer list of housenumbers is not copied,
 * its civic numbers being added by hand (a large complex, often with several entrances or buildings) */
const MAX_TAG_LENGTH = 255;

/** Whether the copies for iD include `addr:postcode`; without it, the postal codes neither are copied nor leave
 * addresses out. TODO: copy them once Canada Post confirms that the RQA postal codes can go in OSM (see also
 * `CHECK_POSTCODES` in matched_addresses/osm.rs). */
export const COPY_POSTCODES = false;

/** Why a combined address to add as a node is not copied: its tags would be incomplete or ambiguous, it is on
 * several points (property registry units with the same address farther than `MAX_SAME_POINT_M`), or it shares its
 * point with other civic numbers which cannot go on one node (see `mergeNodes`): their other tags differ, or
 * their list is longer than `MAX_TAG_LENGTH` */
export type SkippedReason =
    | 'sans_code_postal'
    | 'plusieurs_codes_postaux'
    | 'plusieurs_points'
    | 'point_partage'
    | 'liste_trop_longue';

/** Address nodes to add in OSM, see `osmNodesToAdd` */
export type OsmNodesToAdd = {
    /** Points with their OSM tags, to paste in iD */
    nodes: FeatureCollection<Point>;
    /** Number of addresses left out, by reason */
    skipped: Record<SkippedReason, number>;
};

/**
 * Street name of an OSM address: the combined street name without its discriminator (e.g. `Chemin Central` for
 * `Chemin Central (Havre-aux-Maisons)`), which goes in the `official_name` of the OSM street, the `addr:street`
 * matching its `name` (as `osm_addresses` in matched_addresses/osm.rs)
 * @param street Corrected combined street name
 * @returns The street name for `addr:street`
 */
const addrStreet = (street: string): string => street.split(' (')[0];

/**
 * `addr:city` of an address: the Canada Post municipality name when there is a single one (after the municipality
 * name in `villes`), otherwise the municipality name
 * @param cities Accepted city names, the municipality name first (`villes` of the combined address)
 * @returns The city, undefined without names
 */
export const addrCity = (cities: string[]): string | undefined =>
    cities.length === 2 ? cities[1] : cities[0];

/**
 * Single node of the distinct civic numbers combined on the same point (the property registry has one point for
 * them, e.g. 1062 and 1062A, or the civic numbers of a range): their housenumbers in one `addr:housenumber`,
 * separated by semicolons in numeric order (`1062;1062A`). They are moved by hand on their own doors in OSM later,
 * when the building has several.
 * @param nodes Nodes on the same point, more than one
 * @returns The node, or why there is none: `point_partage` when they do not have the same other tags (another
 * street, units, which would then apply to every civic number), `liste_trop_longue` when the list is longer than
 * `MAX_TAG_LENGTH`
 */
const mergeNodes = (nodes: Feature<Point>[]): Feature<Point> | SkippedReason => {
    const otherTags = (node: Feature<Point>) =>
        JSON.stringify({ ...node.properties, 'addr:housenumber': undefined });
    if (nodes.some((node) => otherTags(node) !== otherTags(nodes[0]))) {
        return 'point_partage';
    }
    const housenumbers = nodes
        .map((node) => String(node.properties?.['addr:housenumber']))
        .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
        .join(';');
    if (housenumbers.length > MAX_TAG_LENGTH) {
        return 'liste_trop_longue';
    }
    return {
        ...nodes[0],
        properties: { ...nodes[0].properties, 'addr:housenumber': housenumbers },
    };
};

/**
 * Combined addresses of the map view to add in OSM as nodes, as GeoJSON points with their OSM tags: those not in
 * OSM and not in a building having an entrance (`ajout_osm` = `noeud`; an address in such a building goes on an
 * entrance in iD), on a complete combined street. With the postal codes, an address without a single RQA postal
 * code is left out, the whole address being required in OSM. An address of several property registry units (e.g. the units of a lot)
 * is added once when they are on the same point, and left out otherwise. Its units go in `addr:unit`, separated
 * by semicolons. Distinct civic numbers on the same point go on a single node (see `mergeNodes`), and are left
 * out when they cannot.
 * @param addresses Addresses of the map view (see `get_matched_addresses_geojson`)
 * @param withPostcode Whether to add `addr:postcode` (see `COPY_POSTCODES`)
 * @returns The nodes and the numbers of addresses left out
 */
export const osmNodesToAdd = (
    addresses: FeatureCollection | undefined,
    withPostcode = COPY_POSTCODES
): OsmNodesToAdd => {
    const skipped: Record<SkippedReason, number> = {
        sans_code_postal: 0,
        plusieurs_codes_postaux: 0,
        plusieurs_points: 0,
        point_partage: 0,
        liste_trop_longue: 0,
    };
    // Points of each address, by its tags
    const byAddress = new Map<string, Feature<Point>[]>();
    for (const { properties, geometry } of addresses?.features ?? []) {
        if (
            !properties?.combinee ||
            properties.osm !== 'absente' ||
            properties.ajout_osm !== 'noeud' ||
            !properties.rue ||
            geometry.type !== 'Point'
        ) {
            continue;
        }
        const postalCodes: string[] = properties.code_postal?.split(', ') ?? [];
        if (withPostcode && postalCodes.length !== 1) {
            skipped[postalCodes.length ? 'plusieurs_codes_postaux' : 'sans_code_postal']++;
            continue;
        }
        const tags: Record<string, string> = {
            // With its civic suffix, a distinct address (1062A)
            'addr:housenumber': `${properties.numero}${properties.suffixe ?? ''}`,
            'addr:street': addrStreet(properties.rue),
        };
        if (properties.unites) {
            tags['addr:unit'] = properties.unites.split(', ').join(';');
        }
        if (withPostcode) {
            tags['addr:postcode'] = postalCodes[0];
        }
        const city = addrCity(properties.villes ?? []);
        if (city) {
            tags['addr:city'] = city;
        }
        const key = JSON.stringify(tags);
        byAddress.set(key, [
            ...(byAddress.get(key) ?? []),
            { type: 'Feature', properties: tags, geometry },
        ]);
    }
    // Nodes by point: several distinct civic numbers can be combined on the same one
    const byPoint = new Map<string, Feature<Point>[]>();
    for (const [first, ...others] of byAddress.values()) {
        if (
            others.every((other) => distance(first, other, { units: 'meters' }) <= MAX_SAME_POINT_M)
        ) {
            const key = first.geometry.coordinates.join(',');
            byPoint.set(key, [...(byPoint.get(key) ?? []), first]);
        } else {
            skipped.plusieurs_points++;
        }
    }
    const features: Feature<Point>[] = [];
    for (const nodes of byPoint.values()) {
        const node = nodes.length === 1 ? nodes[0] : mergeNodes(nodes);
        if (typeof node === 'string') {
            skipped[node] += nodes.length;
        } else {
            features.push(node);
        }
    }
    return { nodes: { type: 'FeatureCollection', features }, skipped };
};
