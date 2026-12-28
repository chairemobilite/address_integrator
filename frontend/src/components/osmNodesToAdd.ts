import { destination, distance } from '@turf/turf';
import type { Feature, FeatureCollection, Point } from 'geojson';

/** Largest distance, in metres, between the points of the same address to add a single node, as the tolerance of
 * a combined address on its OSM address (`MAX_OSM_DISTANCE_M` in matched_addresses/osm.rs); farther, the points are
 * of distinct properties of the property registry with the same address, to validate by hand */
const MAX_SAME_POINT_M = 5;

/** Longest value of an OSM tag, in characters (limit of the OSM API): a longer list of housenumbers is not copied,
 * its civic numbers being added by hand (a large complex, often with several entrances or buildings) */
export const MAX_TAG_LENGTH = 255;

/**
 * Values of an OSM tag with a list (e.g. the units of `addr:flats`) in lists separated by semicolons, each one not
 * longer than `MAX_TAG_LENGTH`: a list too long for one tag goes on several OSM elements
 * @param values Values of the list, in their order, each one shorter than `MAX_TAG_LENGTH`
 * @returns The lists, each one a tag value, none without values
 */
export const tagValueLists = (values: string[]): string[] => {
    const lists: string[] = [];
    for (const value of values) {
        const last = lists[lists.length - 1];
        if (last !== undefined && last.length + 1 + value.length <= MAX_TAG_LENGTH) {
            lists[lists.length - 1] = `${last};${value}`;
        } else {
            lists.push(value);
        }
    }
    return lists;
};

/**
 * Elements of the `addr:flats` list of the OSM address of a combined address with units. The address without unit
 * is an address of its own when the RQA has it: an empty first element (`;1;2`), the housenumber alone being the
 * building of the units otherwise.
 * @param units Units of the combined address
 * @param withoutUnit Whether the address without unit is an address too (`sans_unite`)
 * @returns The elements of the list, in their order
 */
export const unitListElements = (units: string[], withoutUnit: boolean): string[] =>
    withoutUnit ? ['', ...units] : units;

/** Distance, in metres, between the nodes of a point whose civic numbers cannot go on one node (see `nodesOfPoint`),
 * on a line from west to east centred on the point: chosen by us, far enough to select each node in iD and for the
 * OSM validators not to report duplicates, the nodes staying within `MAX_SAME_POINT_M` of the point */
const NODE_SPACING_M = 1;

/** Whether the copies for iD include `addr:postcode`; without it, the postal codes neither are copied nor leave
 * addresses out. The RQA postal codes can go in OSM, for Quebec only (see `CHECK_POSTCODES` in
 * matched_addresses/osm.rs). */
export const COPY_POSTCODES = true;

/** Whether the copies for iD include the units of the addresses in `addr:flats`: the units are not added to OSM, as
 * decided with the OSM community of Quebec, those of a residential tower being too many to list (see `CHECK_UNITS`
 * in matched_addresses/osm.rs). */
export const COPY_UNITS = false;

/** Why a combined address to add as a node is not copied: its tags would be incomplete or ambiguous (its
 * `addr:city` to choose by hand, see `ville_a_choisir`), it is on several points (property registry units with the
 * same address farther than `MAX_SAME_POINT_M`), it is one of the distinct doors of its civic number
 * (`portes_distinctes`), which its tags do not tell apart, the units not being in OSM, its point is not placed by
 * hand on its door yet (`a_placer`, see `placedOnly` in `osmNodesToAdd`), it is of a property registry unit on several
 * streets (`plusieurs_rues`, see `placedOnly` too), whose single point is not on the door of each address, its point is
 * not the one of a property registry unit (`point_hors_role`, see `placedOnly` too), or the list of its units, or of the
 * civic numbers of its point (see `nodesOfPoint`), is longer than `MAX_TAG_LENGTH` */
export type SkippedReason =
    | 'sans_code_postal'
    | 'plusieurs_codes_postaux'
    | 'ville_a_choisir'
    | 'plusieurs_points'
    | 'portes_distinctes'
    | 'a_placer'
    | 'plusieurs_rues'
    | 'point_hors_role'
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
 * Nodes of the distinct civic numbers combined on the same point (the property registry has one point for them,
 * e.g. 1062 and 1062A, or the civic numbers of a range). Those with the same other tags go on one node, their
 * housenumbers in one `addr:housenumber`, separated by semicolons in numeric order (`1062;1062A`): they are moved
 * by hand on their own doors in OSM later, when the building has several. Those with other tags (units, which
 * would then apply to every civic number of the node, or another street) have their own node: 795 with its unit 1
 * and 795B are two nodes. Several nodes are `NODE_SPACING_M` apart, on a line from west to east centred on the
 * point, in the order of their housenumbers.
 * @param nodes Nodes on the same point, more than one
 * @returns The nodes, and the number of civic numbers left out, their list being longer than `MAX_TAG_LENGTH`
 */
const nodesOfPoint = (nodes: Feature<Point>[]): { merged: Feature<Point>[]; tooLong: number } => {
    const housenumber = (node: Feature<Point>) => String(node.properties?.['addr:housenumber']);
    const byOtherTags = new Map<string, Feature<Point>[]>();
    for (const node of nodes) {
        const key = JSON.stringify({ ...node.properties, 'addr:housenumber': undefined });
        byOtherTags.set(key, [...(byOtherTags.get(key) ?? []), node]);
    }
    const merged: Feature<Point>[] = [];
    let tooLong = 0;
    for (const same of byOtherTags.values()) {
        const housenumbers = same
            .map(housenumber)
            .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
            .join(';');
        if (housenumbers.length > MAX_TAG_LENGTH) {
            tooLong += same.length;
        } else {
            merged.push({
                ...same[0],
                properties: { ...same[0].properties, 'addr:housenumber': housenumbers },
            });
        }
    }
    if (merged.length < 2) {
        return { merged, tooLong };
    }
    merged.sort((a, b) =>
        housenumber(a).localeCompare(housenumber(b), undefined, { numeric: true })
    );
    return {
        merged: merged.map((node, index) => ({
            ...node,
            geometry: destination(
                node.geometry.coordinates,
                (index - (merged.length - 1) / 2) * NODE_SPACING_M,
                90,
                { units: 'meters' }
            ).geometry,
        })),
        tooLong,
    };
};

/**
 * Combined addresses of the map view to add in OSM as nodes, as GeoJSON points with their OSM tags: those not in OSM
 * and not in a building having an entrance (`ajout_osm` = `noeud`; an address in such a building goes on an entrance
 * in iD), on a complete combined street. With the postal codes, an address without a single RQA postal code is left
 * out, the whole address being required in OSM, as is an address whose `addr:city` is to choose by hand, or one of
 * the distinct doors of a civic number. An address of several property registry units (e.g. the units of a lot) is
 * added once when they are on the same point, and left out otherwise. With the units, they go in `addr:flats`,
 * separated by semicolons (see `unitListElements`). Distinct civic numbers on the same point go on a single node when
 * their other tags are the same, else on nodes side by side (see `nodesOfPoint`).
 * @param addresses Addresses of the map view (see `get_matched_addresses_geojson`)
 * @param options.withPostcode Whether to add `addr:postcode` (see `COPY_POSTCODES`)
 * @param options.withUnits Whether to add `addr:flats` (see `COPY_UNITS`)
 * @param options.placedOnly Whether to leave out the addresses whose point is not the one of a property registry unit,
 * is the one of a unit on several streets, or is not placed by hand on their door yet: the nodes sent to OSM as they
 * are, unlike those copied for iD, placed there before they are sent
 * @returns The nodes and the numbers of addresses left out
 */
export const osmNodesToAdd = (
    addresses: FeatureCollection | undefined,
    { withPostcode = COPY_POSTCODES, withUnits = COPY_UNITS, placedOnly = false } = {}
): OsmNodesToAdd => {
    const skipped: Record<SkippedReason, number> = {
        sans_code_postal: 0,
        plusieurs_codes_postaux: 0,
        ville_a_choisir: 0,
        plusieurs_points: 0,
        portes_distinctes: 0,
        a_placer: 0,
        plusieurs_rues: 0,
        point_hors_role: 0,
        liste_trop_longue: 0,
    };
    // Points of each address, by its tags
    const byAddress = new Map<string, Feature<Point>[]>();
    // Those with a point not placed on its door yet
    const toPlace = new Set<string>();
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
        if (properties.ville_a_choisir?.length) {
            skipped.ville_a_choisir++;
            continue;
        }
        if (properties.portes_distinctes) {
            skipped.portes_distinctes++;
            continue;
        }
        if (placedOnly && properties.plusieurs_rues) {
            skipped.plusieurs_rues++;
            continue;
        }
        if (placedOnly && properties.point_hors_role) {
            skipped.point_hors_role++;
            continue;
        }
        const tags: Record<string, string> = {
            // With its civic suffix, a distinct address (1062A)
            'addr:housenumber': `${properties.numero}${properties.suffixe ?? ''}`,
            'addr:street': addrStreet(properties.rue),
        };
        if (withUnits && properties.unites) {
            tags['addr:flats'] = unitListElements(
                properties.unites.split(', '),
                properties.sans_unite === true
            ).join(';');
            if (tags['addr:flats'].length > MAX_TAG_LENGTH) {
                skipped.liste_trop_longue++;
                continue;
            }
        }
        if (withPostcode) {
            tags['addr:postcode'] = postalCodes[0];
        }
        // Discriminator of its street, otherwise the name of its municipality (see `osm_cities` in
        // matched_addresses/osm.rs)
        if (properties.ville) {
            tags['addr:city'] = properties.ville;
        }
        if (properties.ancienne_municipalite) {
            tags['addr:suburb'] = properties.ancienne_municipalite;
        }
        if (properties.arrondissement) {
            tags['addr:borough'] = properties.arrondissement;
        }
        const key = JSON.stringify(tags);
        if (properties.a_placer) {
            toPlace.add(key);
        }
        byAddress.set(key, [
            ...(byAddress.get(key) ?? []),
            { type: 'Feature', properties: tags, geometry },
        ]);
    }
    // Nodes by point: several distinct civic numbers can be combined on the same one
    const byPoint = new Map<string, Feature<Point>[]>();
    for (const [address, [first, ...others]] of byAddress) {
        if (
            others.some((other) => distance(first, other, { units: 'meters' }) > MAX_SAME_POINT_M)
        ) {
            skipped.plusieurs_points++;
        } else if (placedOnly && toPlace.has(address)) {
            skipped.a_placer++;
        } else {
            const key = first.geometry.coordinates.join(',');
            byPoint.set(key, [...(byPoint.get(key) ?? []), first]);
        }
    }
    const features: Feature<Point>[] = [];
    for (const nodes of byPoint.values()) {
        const { merged, tooLong } =
            nodes.length === 1 ? { merged: nodes, tooLong: 0 } : nodesOfPoint(nodes);
        features.push(...merged);
        skipped.liste_trop_longue += tooLong;
    }
    return { nodes: { type: 'FeatureCollection', features }, skipped };
};
