import type { Feature, FeatureCollection, Point } from 'geojson';

import { COPY_POSTCODES, unitListElements } from './osmNodesToAdd.js';

/** Missing address tags to add to OSM addresses, see `osmTagCorrections` */
export type OsmTagCorrections = {
    /** Points of the combined addresses with the `osm_id` of their OSM address and the tags to add, to paste in iD */
    corrections: FeatureCollection<Point>;
    /** Number of addresses left out, with the postal codes: their postal code to add is not a single RQA postal code */
    skipped: number;
};

/**
 * Missing address tags of the OSM addresses of the combined addresses of the map view to complete (`a_completer`:
 * on their point, see `osm_tag_differences` in matched_addresses/osm.rs), as GeoJSON points with the `osm_id` of
 * the OSM address and the tags to add (the iD fork of the Chaire Mobilité adds them without replacing a tag): the
 * city (as `osmNodesToAdd`, unless it is to choose by hand: `ville_a_choisir`), the former municipality
 * (`addr:suburb`), the borough (`addr:borough`), with the postal codes the single RQA postal code, and the units of
 * the address in a list (`addr:flats`, as `osmNodesToAdd`) when OSM has none of them. The other differences (another
 * postal code, city, former municipality or borough, some of the units missing: the others are on the OSM address or
 * on their own nodes) are corrected by hand.
 * With the postal codes, an address whose postal code is missing without a single RQA postal code is left out.
 * @param addresses Addresses of the map view (see `get_matched_addresses_geojson`)
 * @param withPostcode Whether to add `addr:postcode` (see `COPY_POSTCODES`)
 * @returns The corrections and the number of addresses left out
 */
export const osmTagCorrections = (
    addresses: FeatureCollection | undefined,
    withPostcode = COPY_POSTCODES
): OsmTagCorrections => {
    let skipped = 0;
    const features: Feature<Point>[] = [];
    for (const { properties, geometry } of addresses?.features ?? []) {
        const missing: string[] = (properties?.osm_tags_manquants ?? []).filter(
            (tag: string) => withPostcode || tag !== 'addr:postcode'
        );
        if (properties?.osm !== 'a_completer' || !properties.osm_id || geometry.type !== 'Point') {
            continue;
        }
        const postalCodes: string[] = properties.code_postal?.split(', ') ?? [];
        if (missing.includes('addr:postcode') && postalCodes.length !== 1) {
            skipped++;
            continue;
        }
        const tags: Record<string, string> = {};
        if (missing.includes('addr:postcode')) {
            tags['addr:postcode'] = postalCodes[0];
        }
        if (
            missing.includes('addr:city') &&
            properties.ville &&
            !properties.ville_a_choisir?.length
        ) {
            tags['addr:city'] = properties.ville;
        }
        if (missing.includes('addr:suburb') && properties.ancienne_municipalite) {
            tags['addr:suburb'] = properties.ancienne_municipalite;
        }
        if (missing.includes('addr:borough') && properties.arrondissement) {
            tags['addr:borough'] = properties.arrondissement;
        }
        const units: string[] = properties.unites?.split(', ') ?? [];
        if (units.length && properties.osm_unites_manquantes?.length === units.length) {
            tags['addr:flats'] = unitListElements(units, properties.sans_unite === true).join(';');
        }
        if (Object.keys(tags).length) {
            features.push({
                type: 'Feature',
                properties: { osm_id: properties.osm_id, ...tags },
                geometry,
            });
        }
    }
    return { corrections: { type: 'FeatureCollection', features }, skipped };
};
