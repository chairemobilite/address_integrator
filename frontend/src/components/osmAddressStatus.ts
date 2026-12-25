import { ADDRESS_COLORS } from './addressColors.js';
import { MAX_TAG_LENGTH, tagValueLists, unitListElements } from './osmNodesToAdd.js';

import i18n from '../i18n.js';

/** OSM element with the address of a combined address, besides its OSM address (`OtherElement` in
 * matched_addresses/osm_status.rs), its differences being those of `OsmAddressStatus` */
export type OtherOsmElement = Pick<
    OsmAddressStatus,
    | 'osm_tags_manquants'
    | 'osm_code_postal'
    | 'osm_ville'
    | 'osm_ancienne_municipalite'
    | 'osm_arrondissement'
> & {
    osm_id: string;
    /** It is an entrance: another door of the building with the address, to complete */
    osm_entree: boolean;
    /** Its `addr:street`, when it is not the one of the OSM address */
    addr_street: string | null;
};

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
    /** Some of `osm_tags_manquants` have a known value: to add, even when the OSM address is accepted as it is */
    osm_tags_a_ajouter?: boolean;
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
    /** `addr:city` of the combined address in OSM: the discriminator of its street, otherwise its single Canada Post
     * name, otherwise the name of its municipality (see `osm_cities` in matched_addresses/osm.rs); always the name of
     * its municipality in a former municipality */
    ville?: string | null;
    /** City names of the combined address: the municipality name, then the Canada Post names of its postal codes.
     * The Canada Post names are accepted in `addr:city` too, the municipality name when its street has no
     * discriminator or in a former municipality */
    villes?: string[];
    /** Its Canada Post names, when the discriminator of its street (`ville`) is not one of them: its `addr:city` is
     * to choose by hand (see `is_city_to_choose` in matched_addresses/osm.rs) */
    ville_a_choisir?: string[] | null;
    /** `addr:city` of the OSM address, when it is neither `ville` nor a Canada Post name of `villes` */
    osm_ville?: string | null;
    /** Accepted name of which `osm_ville` is a typo, none for another city */
    osm_ville_corrigee?: string | null;
    /** Former municipality of the combined address, its `addr:suburb` in OSM, none outside those of `districts` */
    ancienne_municipalite?: string | null;
    /** `addr:suburb` of the OSM address, when it is not `ancienne_municipalite` */
    osm_ancienne_municipalite?: string | null;
    /** Borough of the combined address, its `addr:borough` in OSM, none outside the boroughs */
    arrondissement?: string | null;
    /** `addr:borough` of the OSM address, when it is not `arrondissement` */
    osm_arrondissement?: string | null;
    /** OSM id of the OSM address accepted by hand: the point of the property registry unit is to correct */
    osm_accepte?: string | null;
    /** Status the OSM address would have, when it is accepted as it is by hand (`force_osm` decision) and unchanged
     * in OSM since: `osm` is then `presente`, or `a_completer` with `osm_tags_a_ajouter` */
    osm_force?: OsmAddressStatus['osm'] | null;
    /** `addr:street` of the OSM address and name of the closest OSM street with this name in another case, closer
     * than the streets with exactly its `addr:street`: one of the two names is to correct in OSM */
    osm_nom_rue_different?: { addr_street: string; rue: string } | null;
    /** The other OSM elements with the address, e.g. the points of interest behind its door, whose address tags are to
     * complete or correct */
    osm_autres_elements?: OtherOsmElement[] | null;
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
        ? i18n.t('osmAddressStatus.cityTypo', { city: osm_ville, corrected: osm_ville_corrigee })
        : i18n.t('osmAddressStatus.cityInsteadOf', { city: osm_ville, expected: ville });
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
        ? i18n.t('osmAddressStatus.missingFlats', { list: lists[0] })
        : i18n.t('osmAddressStatus.missingUnits', { count: units.length });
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
        ? i18n.t('osmAddressStatus.missingWithoutUnit', { list })
        : i18n.t('osmAddressStatus.missingWithoutUnitLong');
};

/**
 * Text of the `addr:street` of the OSM address and of the name of the closest OSM street, which differ by their case:
 * one of the two is to correct in OSM
 * @param names `osm_nom_rue_different`
 * @returns The text
 */
const streetNameText = ({ addr_street, rue }: { addr_street: string; rue: string }): string =>
    i18n.t('osmAddressStatus.streetName', { addrStreet: addr_street, street: rue });

/**
 * Text of the `addr:postcode`, `addr:city`, `addr:suburb` and `addr:borough` of the OSM address which are not those of
 * the combined address: errors to correct by hand, unlike the missing tags
 * @param status OSM status of the address
 * @returns The text, empty when none is different
 */
export const otherValuesText = ({
    osm_code_postal,
    code_postal,
    ville,
    osm_ville,
    osm_ville_corrigee,
    ancienne_municipalite,
    osm_ancienne_municipalite,
    arrondissement,
    osm_arrondissement,
}: OsmAddressStatus): string =>
    [
        osm_code_postal
            ? i18n.t('osmAddressStatus.postcodeInsteadOf', {
                  postcode: osm_code_postal,
                  expected: code_postal,
              })
            : undefined,
        cityText(ville, osm_ville, osm_ville_corrigee),
        osm_ancienne_municipalite
            ? i18n.t('osmAddressStatus.suburbInsteadOf', {
                  suburb: osm_ancienne_municipalite,
                  expected: ancienne_municipalite,
              })
            : undefined,
        osm_arrondissement
            ? i18n.t('osmAddressStatus.boroughInsteadOf', {
                  borough: osm_arrondissement,
                  expected: arrondissement,
              })
            : undefined,
    ]
        .filter(Boolean)
        .join('; ');

/**
 * Text of the `addr:postcode`, `addr:city`, `addr:suburb` and `addr:borough` missing on the OSM address, each with its
 * value on the combined address when known (the city is not when it is to choose by hand)
 * @param status OSM status of the address
 * @returns The text, undefined without missing tag
 */
const missingTagsText = ({
    osm_tags_manquants,
    code_postal,
    ville,
    ville_a_choisir,
    ancienne_municipalite,
    arrondissement,
}: OsmAddressStatus): string | undefined => {
    if (!osm_tags_manquants?.length) {
        return undefined;
    }
    const city = ville_a_choisir?.length ? undefined : ville;
    const names: Record<string, string> = {
        'addr:postcode': i18n.t('osmAddressStatus.postcode', { postcode: code_postal ?? '' }),
        'addr:city': i18n.t('osmAddressStatus.city', { city: city ?? '' }),
        'addr:suburb': i18n.t('osmAddressStatus.suburb', { suburb: ancienne_municipalite ?? '' }),
        'addr:borough': i18n.t('osmAddressStatus.borough', { borough: arrondissement ?? '' }),
    };
    return i18n.t('osmAddressStatus.missingTags', {
        tags: osm_tags_manquants.map((tag) => names[tag].trim()).join(', '),
    });
};

/**
 * Text of the differences of the other doors with the address (`osm_autres_elements` which are entrances), those with
 * the same differences together: a large building can have tens of doors
 * @param status OSM status of the address
 * @returns The text, undefined when each door has the whole address
 */
const otherDoorsText = (status: OsmAddressStatus): string | undefined => {
    const idsByDifferences = new Map<string, string[]>();
    for (const door of status.osm_autres_elements ?? []) {
        if (door.osm_entree) {
            const doorStatus = { ...status, osm_ville_corrigee: null, ...door };
            const differences = [missingTagsText(doorStatus), otherValuesText(doorStatus)]
                .filter(Boolean)
                .join(', ');
            idsByDifferences.set(differences, [
                ...(idsByDifferences.get(differences) ?? []),
                door.osm_id,
            ]);
        }
    }
    const texts = [...idsByDifferences].map(([differences, ids]) =>
        i18n.t('osmAddressStatus.otherDoors', {
            count: ids.length,
            ids: ids.join(', '),
            differences,
        })
    );
    return texts.length ? texts.join('; ') : undefined;
};

/**
 * Text of the differences of the address tags of the OSM address, and of the other doors with the address, with the
 * combined address
 * @param status OSM status of the address
 * @returns The text, empty without differences
 */
const tagDifferencesText = (status: OsmAddressStatus): string =>
    [
        missingTagsText(status),
        missingUnitsText(status),
        missingAddressWithoutUnitText(status.osm_unites_avec_sans_unite),
        status.osm_nom_rue_different
            ? i18n.t('osmAddressStatus.streetNameToCorrect', {
                  names: streetNameText(status.osm_nom_rue_different),
              })
            : undefined,
        otherValuesText(status),
        otherDoorsText(status),
    ]
        .filter(Boolean)
        .join('; ');

/**
 * Text of the OSM status of a combined address
 * @param status OSM status of the address
 * @returns The text, undefined without status (e.g. a unit with its own point)
 */
export const osmStatusText = (status: OsmAddressStatus): string | undefined => {
    const { osm, osm_id, osm_type, osm_entree, distance_osm_m, osm_doublons, ajout_osm } = status;
    if (osm === 'doublon_osm') {
        return i18n.t('osmAddressStatus.duplicates', { ids: osm_doublons?.join(', ') });
    }
    if (osm === 'rue_a_valider') {
        return i18n.t('osmAddressStatus.streetToValidate');
    }
    if (osm === 'absente') {
        return ajout_osm === 'porte'
            ? i18n.t('osmAddressStatus.missingOnEntrance')
            : i18n.t('osmAddressStatus.missingAsNode');
    }
    if (osm === undefined) {
        return undefined;
    }
    // OSM element type, as shown
    const type = osm_entree
        ? i18n.t('osmAddressStatus.types.entrance')
        : i18n.t(`osmAddressStatus.types.${osm_type}`, { defaultValue: osm_type });
    const differences = tagDifferencesText(status);
    const accepted =
        status.osm_accepte && status.osm_accepte === osm_id
            ? `; ${i18n.t('osmAddressStatus.accepted')}`
            : '';
    const forced = status.osm_force ? `; ${i18n.t('osmAddressStatus.forced')}` : '';
    const street = status.osm_nom_rue_different;
    // Its street is then the one with exactly its `addr:street`, farther: not really on another section
    if (street && osm === 'autre_section') {
        return i18n.t('osmAddressStatus.streetNameInOsm', {
            names: streetNameText(street),
            element: i18n.t('osmAddressStatus.element', {
                type,
                id: osm_id,
                distance: distance_osm_m,
            }),
        });
    }
    const elementOnly = `${i18n.t('osmAddressStatus.element', { type, id: osm_id, distance: distance_osm_m })}${accepted}${forced}`;
    // To complete: what is missing or different comes first, it is what is left to do
    if (osm === 'a_completer') {
        return i18n.t('osmAddressStatus.toComplete', { differences, element: elementOnly });
    }
    const element = `${elementOnly}${differences ? `; ${differences}` : ''}`;
    if (osm === 'autre_section') {
        return i18n.t('osmAddressStatus.otherSection', { element });
    }
    // To correct: only its point differs, farther from the point of the address than the tolerance
    return osm === 'presente'
        ? i18n.t('osmAddressStatus.present', { element })
        : i18n.t('osmAddressStatus.tooFar', { element });
};
