import { ADDRESS_COLORS } from './addressColors.js';

/** OSM status of a combined address (see `get_matched_addresses_geojson` in matched_addresses/mod.rs) */
export type OsmAddressStatus = {
    /**
     * Street to validate first (its combined street is not complete), in OSM within 1 m of the combined
     * point, farther (to correct or confirm), only on another section of the street (its OSM street has
     * another discriminator in its `official_name`, to check), or not in OSM
     */
    osm?: 'rue_a_valider' | 'presente' | 'a_corriger' | 'autre_section' | 'absente';
    osm_id?: string | null;
    /** `node`, `way` or `relation`: a way or relation is at the center of the building */
    osm_type?: string | null;
    distance_osm_m?: number | null;
    /** For an address not in OSM: placed on an entrance of its building (in iD), or added as a node */
    ajout_osm?: 'porte' | 'noeud' | null;
};

/** Outline of the combined address points in OSM, within 1 m, farther or on another section; white otherwise */
export const OSM_STATUS_COLORS = {
    presente: '#1b5e20',
    a_corriger: ADDRESS_COLORS.osm,
    autre_section: '#6a1b9a',
};

/** OSM element types, as shown */
const OSM_TYPES: Record<string, string> = {
    node: 'nœud',
    way: 'bâtiment',
    relation: 'relation',
};

/**
 * Text of the OSM status of a combined address
 * @param status OSM status of the address
 * @returns The text, undefined without status (e.g. a unit with its own point)
 */
export const osmStatusText = ({
    osm,
    osm_id,
    osm_type,
    distance_osm_m,
    ajout_osm,
}: OsmAddressStatus): string | undefined => {
    if (osm === 'rue_a_valider') {
        return 'Rue à valider avant l’adresse';
    }
    if (osm === 'absente') {
        return ajout_osm === 'porte'
            ? 'Absente : à placer sur une entrée du bâtiment (iD)'
            : 'Absente : à ajouter comme nœud';
    }
    if (osm === undefined) {
        return undefined;
    }
    const element = `${OSM_TYPES[osm_type ?? ''] ?? osm_type} ${osm_id}, à ${distance_osm_m} m`;
    if (osm === 'autre_section') {
        return `Sur une autre section de la rue, à vérifier (${element})`;
    }
    return osm === 'presente' ? `Présente (${element})` : `À corriger ou confirmer (${element})`;
};
