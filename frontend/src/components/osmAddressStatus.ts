import { ADDRESS_COLORS } from './addressColors.js';

/** OSM status of a combined address (see `get_matched_addresses_geojson` in matched_addresses/mod.rs) */
export type OsmAddressStatus = {
    /**
     * Street to validate first (its combined street is not complete), on several OSM points without
     * entrance (`osm_doublons`, to correct in OSM), in OSM within 1 m of the combined
     * point with the whole address, within 1 m with a missing address tag or another postal code (to complete),
     * farther (to correct or confirm), only on another section of the street (its OSM street has
     * another discriminator in its `official_name`, to check), or not in OSM
     */
    osm?:
        | 'rue_a_valider'
        | 'doublon_osm'
        | 'presente'
        | 'a_completer'
        | 'a_corriger'
        | 'autre_section'
        | 'absente';
    osm_id?: string | null;
    /** `node`, `way` or `relation`: a way or relation is at the center of the building */
    osm_type?: string | null;
    /** The OSM address is an entrance, preferred to a point of interest with the same address */
    osm_entree?: boolean | null;
    distance_osm_m?: number | null;
    /** Ids of the OSM points with the address, none on an entrance */
    osm_doublons?: string[] | null;
    /** For an address not in OSM: placed on an entrance of its building (in iD), or added as a node */
    ajout_osm?: 'porte' | 'noeud' | null;
    /** RQA postal codes of the combined address, comma separated */
    code_postal?: string | null;
    /** Address tags missing on the OSM address, e.g. `addr:postcode` */
    osm_tags_manquants?: string[] | null;
    /** `addr:postcode` of the OSM address, when it is not one of the postal codes of the combined address */
    osm_code_postal?: string | null;
};

/** Outline of the combined address points in OSM, within 1 m, to complete, farther, on another section or on several
 * points; white otherwise */
export const OSM_STATUS_COLORS = {
    presente: '#a5d6a7',
    a_completer: '#f9a825',
    a_corriger: ADDRESS_COLORS.osm,
    autre_section: '#6a1b9a',
    doublon_osm: '#c62828',
};

/** Fill opacity of the points already in OSM within 1 m, faded so the addresses to add or correct stand out */
export const PRESENT_FILL_OPACITY = 0.2;
/** Outline width in pixels of the points already in OSM within 1 m, wider than the others to show the confirmation */
export const PRESENT_STROKE_WIDTH = 3;

/** OSM element types, as shown */
const OSM_TYPES: Record<string, string> = {
    node: 'nœud',
    way: 'bâtiment',
    relation: 'relation',
};

/**
 * Text of the differences of the address tags of the OSM address with the combined address
 * @param status OSM status of the address
 * @returns The text, empty without differences
 */
const tagDifferencesText = ({
    osm_tags_manquants,
    osm_code_postal,
    code_postal,
}: OsmAddressStatus): string =>
    [
        osm_tags_manquants?.length ? `manque ${osm_tags_manquants.join(', ')}` : undefined,
        osm_code_postal ? `addr:postcode ${osm_code_postal} au lieu de ${code_postal}` : undefined,
    ]
        .filter(Boolean)
        .join(' ; ');

/**
 * Text of the OSM status of a combined address
 * @param status OSM status of the address
 * @returns The text, undefined without status (e.g. a unit with its own point)
 */
export const osmStatusText = (status: OsmAddressStatus): string | undefined => {
    const { osm, osm_id, osm_type, osm_entree, distance_osm_m, osm_doublons, ajout_osm } = status;
    if (osm === 'doublon_osm') {
        return `Plusieurs points OSM avec cette adresse, sans entrée : à corriger (${osm_doublons?.join(', ')})`;
    }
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
    const type = osm_entree ? 'entrée' : (OSM_TYPES[osm_type ?? ''] ?? osm_type);
    const differences = tagDifferencesText(status);
    const element = `${type} ${osm_id}, à ${distance_osm_m} m${differences ? ` ; ${differences}` : ''}`;
    if (osm === 'autre_section') {
        return `Sur une autre section de la rue, à vérifier (${element})`;
    }
    if (osm === 'a_completer') {
        return `À compléter (${element})`;
    }
    return osm === 'presente' ? `Présente (${element})` : `À corriger ou confirmer (${element})`;
};
