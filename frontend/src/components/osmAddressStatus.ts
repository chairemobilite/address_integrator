import { ADDRESS_COLORS } from './addressColors.js';
import { MAX_TAG_LENGTH, tagValueLists, unitListElements } from './osmNodesToAdd.js';

/** OSM status of a combined address (see `get_matched_addresses_geojson` in matched_addresses/mod.rs) */
export type OsmAddressStatus = {
    /**
     * Street to validate first (its combined street is not complete), on several OSM points without
     * entrance (`osm_doublons`, to correct in OSM), in OSM on the combined point (within
     * `MAX_OSM_DISTANCE_M` of matched_addresses/osm.rs) with the whole address, on the point with a missing address
     * tag or another postal code (to complete),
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
    /** Units of the combined address which no OSM address of its civic number on its street has in `addr:flats` */
    osm_unites_manquantes?: string[] | null;
    /** Units of the combined address, comma separated */
    unites?: string | null;
    /** With units: the address without unit is an address too, the RQA having it */
    sans_unite?: boolean | null;
    /** When no OSM address of its civic number is without unit while `sans_unite`: the `addr:flats` of its OSM
     * address with an empty first element for the address without unit (`;1;2`) */
    osm_unites_avec_sans_unite?: string | null;
    /** `addr:postcode` of the OSM address, when it is not one of the postal codes of the combined address */
    osm_code_postal?: string | null;
    /** `addr:city` of the combined address in OSM: the discriminator of its street, otherwise the name of its
     * municipality (see `osm_cities` in matched_addresses/osm.rs) */
    ville?: string | null;
    /** City names of the combined address: the municipality name, then the Canada Post names of its postal codes.
     * The Canada Post names are accepted in `addr:city` too, the municipality name only when it is `ville` */
    villes?: string[];
    /** `addr:city` of the OSM address, when it is neither `ville` nor a Canada Post name of `villes` */
    osm_ville?: string | null;
    /** Accepted name of which `osm_ville` is a typo, none for another city */
    osm_ville_corrigee?: string | null;
    /** OSM id of the OSM address accepted by hand: the point of the property registry unit is to correct */
    osm_accepte?: string | null;
    /** Status the OSM address would have, when it is accepted as it is by hand (`force_osm` decision) and unchanged
     * in OSM since: `osm` is then `presente` */
    osm_force?: OsmAddressStatus['osm'] | null;
    /** `addr:street` of the OSM address and name of the closest OSM street with this name in another case, closer
     * than the streets with exactly its `addr:street`: one of the two names is to correct in OSM */
    osm_nom_rue_different?: { addr_street: string; rue: string } | null;
};

/** Outline of the combined address points in OSM, on the point, to complete, farther, on another section or on several
 * points; white otherwise */
export const OSM_STATUS_COLORS = {
    presente: '#a5d6a7',
    a_completer: '#f9a825',
    a_corriger: ADDRESS_COLORS.osm,
    autre_section: '#6a1b9a',
    doublon_osm: '#c62828',
};

/** OSM statuses from the worst one: to correct in OSM first, then to check, to complete, to add, and in OSM */
export const OSM_STATUS_SEVERITY: NonNullable<OsmAddressStatus['osm']>[] = [
    'doublon_osm',
    'a_corriger',
    'autre_section',
    'a_completer',
    'absente',
    'rue_a_valider',
    'presente',
];

/** OSM statuses of a combined address to correct, check or complete by hand in OSM: among the addresses to
 * validate. Same as `OSM_STATUSES_TO_CORRECT` in the api-server (to_validate.rs). */
export const OSM_STATUSES_TO_CORRECT: OsmAddressStatus['osm'][] = [
    'doublon_osm',
    'a_corriger',
    'autre_section',
    'a_completer',
];

/**
 * Worst OSM status of addresses (see `OSM_STATUS_SEVERITY`)
 * @param statuses OSM statuses, undefined for an address without status
 * @returns The worst status, undefined when none
 */
export const worstOsmStatus = (statuses: unknown[]): OsmAddressStatus['osm'] =>
    OSM_STATUS_SEVERITY.find((status) => statuses.includes(status));

/** Fill opacity of the points already in OSM on the point, faded so the addresses to add or correct stand out */
export const PRESENT_FILL_OPACITY = 0.2;
/** Outline width in pixels of the points already in OSM on the point, wider than the others to show the confirmation */
export const PRESENT_STROKE_WIDTH = 3;

/** OSM element types, as shown */
const OSM_TYPES: Record<string, string> = {
    node: 'nœud',
    way: 'bâtiment',
    relation: 'relation',
};

/**
 * Text of the `addr:city` of the OSM address when it is not an accepted name
 * @param ville `addr:city` of the combined address in OSM
 * @param osm_ville `addr:city`, undefined when accepted
 * @param osm_ville_corrigee Accepted name of which `osm_ville` is a typo
 * @returns The text, undefined when accepted
 */
const cityText = (
    ville: OsmAddressStatus['ville'],
    osm_ville: OsmAddressStatus['osm_ville'],
    osm_ville_corrigee: OsmAddressStatus['osm_ville_corrigee']
): string | undefined => {
    if (!osm_ville) {
        return undefined;
    }
    return osm_ville_corrigee
        ? `addr:city ${osm_ville} : faute, ${osm_ville_corrigee}`
        : `addr:city ${osm_ville} au lieu de ${ville}`;
};

/**
 * Text of the units missing in OSM: their list as the value of `addr:flats`, or their number when the list is too
 * long for one tag (see `tagValueLists`). When OSM has none of the units, the list is the one to add to the OSM
 * address, with the address without unit (see `unitListElements`).
 * @param status OSM status of the address
 * @returns The text, undefined without missing units
 */
const missingUnitsText = ({
    osm_unites_manquantes,
    unites,
    sans_unite,
}: OsmAddressStatus): string | undefined => {
    const units = osm_unites_manquantes ?? [];
    const everyUnit = units.length === unites?.split(', ').length;
    const lists = tagValueLists(unitListElements(units, everyUnit && sans_unite === true));
    if (lists.length === 0) {
        return undefined;
    }
    return lists.length === 1
        ? `manque addr:flats ${lists[0]}`
        : `manque ${units.length} unités dans addr:flats`;
};

/**
 * Text of the address without unit missing in OSM, its units being in OSM: the `addr:flats` to set on its OSM
 * address, when it fits in one tag
 * @param list `osm_unites_avec_sans_unite`
 * @returns The text, undefined when the address without unit is in OSM or is not an address
 */
const missingAddressWithoutUnitText = (list: string | null | undefined): string | undefined => {
    if (!list) {
        return undefined;
    }
    return list.length <= MAX_TAG_LENGTH
        ? `manque l’adresse sans unité : addr:flats ${list}`
        : 'manque l’adresse sans unité : « ; » au début de addr:flats';
};

/**
 * Text of the `addr:street` of the OSM address and of the name of the closest OSM street, which differ by their case:
 * one of the two is to correct in OSM
 * @param names `osm_nom_rue_different`
 * @returns The text
 */
const streetNameText = ({ addr_street, rue }: { addr_street: string; rue: string }): string =>
    `addr:street « ${addr_street} » pour l’adresse, « ${rue} » pour la rue la plus proche`;

/**
 * Text of the differences of the address tags of the OSM address with the combined address
 * @param status OSM status of the address
 * @returns The text, empty without differences
 */
const tagDifferencesText = (status: OsmAddressStatus): string => {
    const {
        osm_tags_manquants,
        osm_code_postal,
        code_postal,
        ville,
        osm_ville,
        osm_ville_corrigee,
    } = status;
    return [
        osm_tags_manquants?.length ? `manque ${osm_tags_manquants.join(', ')}` : undefined,
        missingUnitsText(status),
        missingAddressWithoutUnitText(status.osm_unites_avec_sans_unite),
        status.osm_nom_rue_different
            ? `nom de rue à corriger : ${streetNameText(status.osm_nom_rue_different)}`
            : undefined,
        osm_code_postal ? `addr:postcode ${osm_code_postal} au lieu de ${code_postal}` : undefined,
        cityText(ville, osm_ville, osm_ville_corrigee),
    ]
        .filter(Boolean)
        .join(' ; ');
};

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
    const accepted =
        status.osm_accepte && status.osm_accepte === osm_id
            ? ' ; accepté, rôle foncier à corriger'
            : '';
    const forced = status.osm_force ? ' ; accepté tel quel à la main' : '';
    const street = status.osm_nom_rue_different;
    // Its street is then the one with exactly its `addr:street`, farther: not really on another section
    if (street && osm === 'autre_section') {
        return `Nom de rue à corriger dans OSM : ${streetNameText(street)} (${type} ${osm_id}, à ${distance_osm_m} m)`;
    }
    const element = `${type} ${osm_id}, à ${distance_osm_m} m${accepted}${forced}${differences ? ` ; ${differences}` : ''}`;
    if (osm === 'autre_section') {
        return `Sur une autre section de la rue, à vérifier (${element})`;
    }
    if (osm === 'a_completer') {
        return `À compléter (${element})`;
    }
    // To correct: only its point differs, farther from the point of the address than the tolerance
    return osm === 'presente'
        ? `Présente (${element})`
        : `Point OSM trop loin du point de l’adresse : à corriger ou confirmer (${element})`;
};
