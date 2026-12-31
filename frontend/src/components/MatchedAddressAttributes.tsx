import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import i18n from '../i18n.js';
import { request } from '../socket.js';
import AddressDecisionMenu, {
    type AddressAction,
    NO_DECISION,
    savedDecision,
} from './AddressDecisionMenu.js';
import {
    autoIgnoredReasonText,
    revalidationText,
    unmatchedReasonText,
} from './unmatchedReasons.js';
import { osmStatusText, type OsmAddressStatus } from './osmAddressStatus.js';
import { tagValueLists } from './osmNodesToAdd.js';
import AttributesTable from './AttributesTable.js';
import { sourceRowDescription } from './sourceRowDescription.js';
import { sourceRowDates } from './sourceRowDates.js';
import RangeCandidates, { rangeWarningText, type RangeCandidate } from './RangeCandidates.js';
import {
    rowValue,
    sourceRowLabel,
    sortedSourceRows,
    sourcesByUnit,
    rqaPostalCodesByUnit,
} from './sourceRowSummary.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';
import { combinedOnPoint, otherUnitIds } from './samePointAddresses.js';

/**
 * Address of the address validation, combined or not, from the properties of its map point (see
 * `MatchedAddresses`). `odonyme` is the RQA street name of a combined address, else the property registry one.
 */
export type MatchedAddress = OsmAddressStatus & {
    /** Property registry unit, null for a RQA address without property registry address (`not_in_pr`) */
    id_provinc: string;
    /**
     * Other property registry units (`id_provinc`) with the same address, combined with it: in its building, or with
     * the address in OSM on their point
     */
    id_provinc_meme_adresse?: string[] | null;
    /** Those of `id_provinc_meme_adresse` in its building, moved with it (e.g. its condominiums) */
    id_provinc_meme_batiment?: string[] | null;
    /** Its units can have distinct doors, to check by hand: not all on the same door, nor integrated in the building
     * by the property registry (see `merge_building_units` in matched_addresses/same_building.rs) */
    portes_a_verifier?: boolean;
    /** Other addresses with apartment numbers have its civic number: its units have their own door or building */
    portes_distinctes?: boolean;
    /** On the point of a property registry unit with addresses on several streets, which is not on the door of each one
     * (see `set_on_several_streets` in matched_addresses/pr.rs) */
    plusieurs_rues?: boolean;
    /** Its point is not the one of a property registry unit: on its RQA point, or on its own point moved by hand */
    point_hors_role?: boolean;
    /** Id of a RQA address without property registry address */
    identifiant_unique_adresse?: string;
    numero: number;
    odonyme: string;
    combinee: boolean;
    /** Municipality code */
    code: number;
    /** RQA street name with this civic number on the street of an address not combined */
    odonyme_rqa?: string;
    /** RQA name of the street of an address not combined whose civic number is not in the RQA on it, e.g. its
     * section (Route 199 (Havre-aux-Maisons)) */
    odonyme_section?: string | null;
    /** Property registry street name of a combined address, in the key of its decision */
    odonyme_pr?: string;
    /** RQA units of a combined address, comma separated, each one a combined address on the same point */
    unites?: string;
    /** Why the address is not combined (see `UNMATCHED_REASONS`) */
    raison?: string;
    /** Decision taken by hand on an address not combined, with its reason */
    decision?: AddressAction | null;
    raison_decision?: string | null;
    /** RQA address proposed for a property registry address missing in the RQA on its street: the closest one with
     * its civic number on another street name (its id, street name and distance in metres), to accept by hand when
     * the street name is wrong in the property registry (`accept_rqa_street` decision) */
    rqa_candidat?: string | null;
    rue_rqa_candidate?: string | null;
    distance_rqa_candidat_m?: number | null;
    /** Reason of its report to the RQA (`signalee`) and to the MAMH (`signalee_mamh`) */
    raison_signalement?: string | null;
    raison_signalement_mamh?: string | null;
    /** Reason of the accepted point of its OSM address (`osm_accepte`) and of its OSM address accepted as it is
     * (`osm_force`) */
    raison_osm_accepte?: string | null;
    raison_osm_force?: string | null;
    /** Civic suffix of a combined address with one, a distinct address (1062A) with its own RQA address */
    suffixe?: string;
    /** Address whose point can be moved by hand on its door (see `MovableAddressMarker`) */
    deplacable?: boolean;
    /** Whether its point was moved by hand */
    deplacee?: boolean;
    /** Its OSM address is far from its RQA point, not moved: to check */
    osm_a_verifier?: boolean;
    /** Point of its OSM address, to save as its point when the OSM address is the right one */
    osm_lon?: number | null;
    osm_lat?: number | null;
    /** Postponed or ignored address whose source changed since, to validate again: without decision, with the reason
     * of the previous one */
    a_revalider?: boolean;
    /** Sources of an ignored address to validate again which changed since (see `revalidationText`) */
    sources_modifiees?: string[] | null;
    /** RQA address without property registry address ignored without a saved decision (see `AUTO_IGNORED_REASON`):
     * its `decision` is `ignore` */
    ignoree_auto?: boolean;
    /** Whether the correction of an address not combined is to report to the RQA */
    signalee?: boolean;
    /** Whether the error of the property registry address is to report to the MAMH */
    signalee_mamh?: boolean;
    /** Units in the numeric civic letters of a property registry address not combined, comma separated */
    unites_pr?: string | null;
    /** Units of the property registry missing in the RQA at this civic number, comma separated: of `unites_pr` for
     * an address not combined, combined when in OSM for a combined one */
    unites_manquantes_rqa?: string | null;
    /** Distance between the RQA and property registry points, in meters */
    distance_rqa_m?: number | null;
    /** Id of the RQA address accepted by hand: the point of the property registry unit, on the wrong lot, is to
     * correct in the corrected property registry of the Chaire Mobilité */
    rqa_accepte?: string | null;
    /** The RQA point of a combined address is on the wrong lot (closer to another street), to report to the RQA */
    rqa_autre_terrain?: boolean;
    /** Label on the map, e.g. the civic number range `7 à 19` */
    etiquette?: string;
    /** Civic numbers of a property registry range missing in the RQA, to keep by hand */
    candidats?: RangeCandidate[];
    /** Why a property registry range is not handled (see `RANGE_WARNINGS`) */
    avertissement_plage?: string | null;
    /** RQA street name of another street around the point having the civic number of an address out of the sequence
     * of its street (`civic_out_of_sequence`): probably the right street name */
    rue_suggeree?: string | null;
};

/** Row of a source of the matched address, as returned by `addresses.matchedAttributes` */
export type SourceRow = {
    /** `rqa_removed`: address which the RQA had in a former version, for an address without RQA address */
    source: 'combined' | 'pr' | 'pr_address' | 'rqa' | 'rqa_removed' | 'dgeq' | 'osm';
    /** `[column, value]` pairs in the table column order */
    attributes: [string, unknown][];
    /** `[longitude, latitude]` of the property registry unit, of the RQA addresses and of the OSM address */
    coordinates: [number, number] | null;
};

/** Combined street name and rows of the sources of a matched address, as returned by `addresses.matchedAttributes` */
export type MatchedAddressSources = {
    /** Parsed corrected (homogenized) name of the combined street */
    street: ParsedStreet | null;
    rows: SourceRow[];
};

/**
 * Combined street name and rows of the sources of matched addresses, undefined while loading: the street of the
 * first one, and the distinct rows of all of them (e.g. the RQA addresses of the civic numbers of a property
 * registry range combined on the point of its unit)
 * @param addresses Matched address clicked on the map, with the other combined addresses of its street on its point
 * (see `combinedOnPoint`), none when no address is selected
 * @param version Incremented after a decision on an address, to load the sources again
 * @param onError Called with the message of a failed request
 */
export const useMatchedAddressSources = (
    addresses: MatchedAddress[],
    version: number,
    onError: (message: string) => void
): MatchedAddressSources | undefined => {
    const [sources, setSources] = React.useState<MatchedAddressSources>();
    // The request is made again when one of the addresses changes
    const keys = JSON.stringify(
        addresses.map(({ id_provinc, id_provinc_meme_adresse, numero, odonyme, odonyme_rqa }) => [
            id_provinc,
            id_provinc_meme_adresse,
            numero,
            odonyme,
            odonyme_rqa,
        ])
    );

    React.useEffect(() => {
        setSources(undefined);
        if (!addresses.length) {
            return;
        }
        // Ignore responses of addresses replaced by newer ones
        let current = true;
        Promise.all(
            addresses.map((address) =>
                request<MatchedAddressSources>('addresses.matchedAttributes', address)
            )
        )
            .then((found) => {
                // The rows shared by the addresses (property registry unit, street) once
                const rows = new Map(
                    found.flatMap(({ rows }) => rows.map((row) => [JSON.stringify(row), row]))
                );
                if (current) {
                    setSources({ street: found[0].street, rows: [...rows.values()] });
                }
            })
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
        // `addresses` changes on every render: its `keys` tell when to load again
    }, [keys, version, onError]);
    return sources;
};

/**
 * Decisions offered on a property registry address not combined, the report of each of its RQA addresses to the RQA
 * being under its RQA source row: its RQA point can be accepted when its point is on
 * the wrong lot (`pr_on_other_street`), its civic number when out of the sequence of its street
 * (`civic_out_of_sequence`), otherwise reported to the MAMH, its units missing in the RQA reported. One whose RQA
 * address is the one of another unit (`rqa_of_other_unit`) cannot be ignored: its civic number would be ignored on
 * its street for the other unit too.
 * @param address Address not combined
 * @returns The decisions, in the order of the menu
 */
const unmatchedActions = (address: MatchedAddress): AddressAction[] => {
    if (address.raison === 'pr_on_other_street') {
        return ['accept_rqa', 'ignore', 'postpone'];
    }
    if (address.raison === 'civic_out_of_sequence') {
        return ['accept_out_of_sequence', 'ignore', 'postpone', 'report_mamh'];
    }
    if (address.raison === 'rqa_of_other_unit') {
        return ['keep', 'postpone'];
    }
    // Combined automatically, ignored by hand: its error is in no source, to report to the MAMH
    if (address.raison === 'ignored') {
        return ['ignore', 'report_mamh'];
    }
    // Missing in the RQA: can be kept as a combined address, reported to the RQA. With a RQA address with its civic
    // number on another street name nearby, it can be combined with it, the street name being then wrong in the
    // property registry: to report to the MAMH
    const keep: AddressAction[] = address.raison === 'not_in_rqa' ? ['keep'] : [];
    const otherStreet: AddressAction[] = address.rqa_candidat ? ['accept_rqa_street'] : [];
    return [
        ...otherStreet,
        ...keep,
        'ignore',
        'postpone',
        ...(address.unites_manquantes_rqa ? (['report'] as const) : []),
        ...(address.rqa_candidat ? (['report_mamh'] as const) : []),
    ];
};

/**
 * Reasons of the reports of an address, for its saved decision (see `savedDecision`)
 * @param address Address of the address validation
 */
const reportReasons = (address: MatchedAddress) => ({
    report: address.raison_signalement,
    report_mamh: address.raison_signalement_mamh,
});

/**
 * Units of a combined address missing in OSM whose list is too long for one tag, as the values of `addr:flats` to
 * copy in OSM (see `tagValueLists`): one per line, a click selecting it whole. A list short enough for one tag is
 * in the text of the OSM status.
 * @param address Combined address
 * @returns The list of the values, nothing when the missing units fit in one tag
 */
const missingOsmUnits = (address: MatchedAddress): React.JSX.Element | false => {
    const lists = tagValueLists(address.osm_unites_manquantes ?? []);
    return (
        lists.length > 1 && (
            <ul
                className="osm-missing-units"
                aria-label={i18n.t('matchedAddressAttributes.missingFlats')}
            >
                {lists.map((list) => (
                    <li key={list}>
                        <code>{list}</code>
                    </li>
                ))}
            </ul>
        )
    );
};

/**
 * Label of an address: its civic number with its civic suffix (1062A), its units or its range (see `etiquette`)
 * @param address Address of the address validation
 * @returns Its label, its civic number without one
 */
const label = (address: MatchedAddress): string => address.etiquette ?? String(address.numero);

/** OSM statuses of an OSM address which differs from its combined address: it can be accepted as it is */
const DIFFERENT_OSM_STATUSES: OsmAddressStatus['osm'][] = [
    'a_completer',
    'a_corriger',
    'autre_section',
];

/**
 * Decisions on the OSM address of a combined address, offered or saved, each one kept with the action of the
 * address. Farther than the tolerance of its point, it
 * can be accepted (see `AddressAction::AcceptOsmButUpdatePr`): it can be the right point, the property registry
 * point being then wrong. Whatever its difference with the combined address (see `DIFFERENT_OSM_STATUSES`), or when
 * it is to check, far from the RQA point of the address (`osm_a_verifier`), it can be accepted as it is (see
 * `AddressAction::ForceOsm`). The OSM address of an address with a civic suffix of the RQA
 * (`identifiant_unique_adresse` of a property registry unit) can only be accepted as it is: the point of its unit is
 * the one of its civic number, not to correct for the civic suffix.
 * @param address Address of the address validation
 * @returns The decisions, in the order of the menu, none without OSM address or property registry address
 */
const osmActions = (address: MatchedAddress): AddressAction[] => {
    if (!address.combinee || !address.id_provinc || !address.osm_id) {
        return [];
    }
    const status = address.osm_force ?? address.osm;
    const updatePr =
        !address.identifiant_unique_adresse &&
        address.decision !== 'keep' &&
        (status === 'a_corriger' || !!address.osm_accepte);
    // In OSM and to check, or checked: accepted as it is by hand
    const toCheck = address.osm_a_verifier || address.osm_force === 'presente';
    return [
        ...(updatePr ? (['accept_osm_but_update_pr'] as const) : []),
        ...(DIFFERENT_OSM_STATUSES.includes(status) || toCheck ? (['force_osm'] as const) : []),
    ];
};

/**
 * Correction of a RQA row to validate or report (see `corrected_units` in rust/backend)
 * @param row RQA source row
 * @returns `invalid` for a civic suffix to validate (e.g. B6), `unit` for a numeric civic suffix moved to the unit,
 * undefined otherwise
 */
const rqaCorrection = (row: SourceRow): 'invalid' | 'unit' | undefined =>
    rowValue(row, 'suffixe_invalide') === 'true'
        ? 'invalid'
        : rowValue(row, 'numero_unite') === '' && rowValue(row, 'unite_corrigee') !== ''
          ? 'unit'
          : undefined;

/**
 * Parsed name and attributes of the combined street and attributes of each source of an address of the address
 * validation, one table per row, with the menu of the decision on the address when it is not combined, on a combined
 * address with an error seen on the imagery, and on each RQA address to report or with a civic suffix to validate
 * (see `rqaCorrection`)
 * @param props.address Address clicked on the map
 * @param props.samePoint Other addresses on its point (see `samePointAddresses`), hidden under it on the map
 * @param props.onSelect Called with one of `samePoint` to show it instead
 * @param props.onOpenStreet Called with the address to open its street in the street validation
 * @param props.sources Combined street name and rows of the address (see `useMatchedAddressSources`), undefined while
 * loading
 * @param props.onDecision Called after a decision is saved or cancelled, with the decision on the address itself
 * when it changed (not on one of its RQA rows)
 * @param props.onError Called with the message of a failed request
 */
const MatchedAddressAttributes = ({
    address,
    samePoint,
    onSelect,
    onOpenStreet,
    sources,
    onDecision,
    onError,
}: {
    address: MatchedAddress;
    samePoint: MatchedAddress[];
    onSelect: (address: MatchedAddress) => void;
    onOpenStreet: (address: MatchedAddress) => void;
    sources?: MatchedAddressSources;
    onDecision: (
        decision?: Partial<
            Pick<
                MatchedAddress,
                | 'combinee'
                | 'raison'
                | 'decision'
                | 'signalee'
                | 'signalee_mamh'
                | 'raison_decision'
                | 'raison_signalement'
                | 'raison_signalement_mamh'
                | 'raison_osm_force'
                | 'raison_osm_accepte'
                | 'osm_accepte'
                | 'osm'
                | 'osm_force'
                | 'osm_a_verifier'
            >
        >
    ) => void;
    onError: (message: string) => void;
}): React.JSX.Element => {
    const { t } = useTranslation();
    const street = sources?.street?.original ?? address.odonyme_section ?? address.odonyme;
    // A combined address with the other combined addresses on its point, side by side
    // The RQA address with the civic number, without unit: the one to accept when the point of the unit is wrong
    const rqaId = sources?.rows
        .filter(
            (row) =>
                row.source === 'rqa' && rowValue(row, 'numero_municipal') === String(address.numero)
        )
        .map((row) => rowValue(row, 'identifiant_unique_adresse'))[0];
    // By civic number then label: a civic suffix is a distinct address (1062, 1062A)
    // On the point of its RQA address rather than of a property registry unit: without one, or with a civic suffix
    // on its own RQA point
    const onRqaPoint = !address.id_provinc || !!address.suffixe;
    const combined = combinedOnPoint(address, samePoint).sort(
        (a, b) => a.numero - b.numero || label(a).localeCompare(label(b))
    );
    const civics = combined.map(label);
    // The other addresses on the point not in the title, e.g. a property registry range not combined, or an address
    // on another street
    const others = samePoint.filter((other) => !combined.includes(other));
    const unitSources = sourcesByUnit(sources?.rows ?? []);
    const units = address.unites?.split(', ') ?? [];
    // The property registry address, without unit, is combined with the units, except on one of the distinct doors
    // of a civic number, whose address without unit is on another one
    const combinedUnits = address.portes_distinctes && !address.sans_unite ? units : ['', ...units];
    const postalCodes = rqaPostalCodesByUnit(sources?.rows ?? []);
    // Menu of the decisions on the OSM address of a combined address of the point: the clicked one gets the saved
    // decision back, the others are loaded again. The action of the address, taken in another menu, is kept. The
    // decision of an address with a civic suffix of the RQA is on its RQA address, the
    // property registry address being the one of its civic number.
    const osmMenu = (combinedAddress: MatchedAddress) => {
        const accepted = !!combinedAddress.osm_accepte;
        const forced = !!combinedAddress.osm_force;
        return (
            <AddressDecisionMenu
                address={
                    combinedAddress.identifiant_unique_adresse
                        ? {
                              source: 'rqa',
                              identifiant_unique_adresse:
                                  combinedAddress.identifiant_unique_adresse,
                          }
                        : {
                              source: 'pr',
                              id_provinc: combinedAddress.id_provinc,
                              numero: combinedAddress.numero,
                              odonyme: combinedAddress.odonyme_pr ?? combinedAddress.odonyme,
                          }
                }
                title={t('matchedAddressAttributes.osmMenu', { label: label(combinedAddress) })}
                actions={osmActions(combinedAddress)}
                saved={
                    accepted || forced
                        ? {
                              ...NO_DECISION,
                              accept_osm_but_update_pr: accepted,
                              accept_osm_but_update_pr_reason:
                                  combinedAddress.raison_osm_accepte ?? null,
                              force_osm: forced,
                              force_osm_reason: combinedAddress.raison_osm_force ?? null,
                          }
                        : undefined
                }
                acceptedOsmId={combinedAddress.osm_accepte ?? combinedAddress.osm_id}
                onChange={(saved) => {
                    if (combinedAddress !== address) {
                        return onDecision();
                    }
                    const nowForced = !!saved?.force_osm;
                    const acceptedStatus = combinedAddress.osm_tags_a_ajouter
                        ? 'a_completer'
                        : 'presente';
                    onDecision({
                        osm_accepte: saved?.accept_osm_but_update_pr
                            ? (combinedAddress.osm_accepte ?? combinedAddress.osm_id)
                            : null,
                        raison_osm_accepte: saved?.accept_osm_but_update_pr_reason ?? null,
                        raison_osm_force: saved?.force_osm_reason ?? null,
                        // Accepted as it is: in OSM, or to complete when it has tags to add, its status without it
                        // kept to offer the menu again
                        ...(nowForced !== forced && {
                            osm: nowForced
                                ? acceptedStatus
                                : (combinedAddress.osm_force ?? undefined),
                            osm_force: nowForced ? combinedAddress.osm : null,
                            // In OSM and far from its RQA point: checked once accepted, to check again otherwise
                            osm_a_verifier: !nowForced && combinedAddress.osm_force === 'presente',
                        }),
                    });
                }}
                onError={onError}
            />
        );
    };
    // The combined street is in its own table
    const sourceRows = sortedSourceRows(
        (sources?.rows ?? []).filter((row) => row.source !== 'combined'),
        street
    ).map(({ row, summary }, index) => (
        <React.Fragment key={index}>
            <AttributesTable
                summary={
                    <>
                        {summary} <small>{sourceRowLabel(row, address.id_provinc)}</small>
                        {sourceRowDescription(row) && (
                            <small className="source-row-description">
                                {sourceRowDescription(row)}
                            </small>
                        )}
                        {sourceRowDates(row) && (
                            <small className="source-row-description">{sourceRowDates(row)}</small>
                        )}
                        {row.source === 'rqa' && rqaCorrection(row) && (
                            <>
                                {' '}
                                <em className="original-address">
                                    {t('matchedAddressAttributes.original')}{' '}
                                    {rowValue(row, 'numero_municipal')}{' '}
                                    {rowValue(row, 'numero_municipal_suffixe')}{' '}
                                    {rowValue(row, 'odonyme_recompose_normal')}
                                </em>
                            </>
                        )}
                    </>
                }
                attributes={row.attributes}
                open={false}
            />
            {/* The RQA address of a property registry address is reported to the RQA here: a RQA address
                without property registry address is reported in its own menu */}
            {row.source === 'rqa' && (rqaCorrection(row) || address.id_provinc) && (
                <AddressDecisionMenu
                    address={{
                        source: 'rqa',
                        identifiant_unique_adresse: rowValue(row, 'identifiant_unique_adresse'),
                    }}
                    title={
                        rqaCorrection(row)
                            ? t('matchedAddressAttributes.rqaSuffix', {
                                  suffix: rowValue(row, 'numero_municipal_suffixe'),
                              })
                            : t('matchedAddressAttributes.rqaError')
                    }
                    actions={
                        rqaCorrection(row) === 'invalid'
                            ? ['unit', 'suffix', 'postpone', 'report']
                            : ['report']
                    }
                    saved={savedDecision(
                        rowValue(row, 'decision'),
                        rowValue(row, 'signalee'),
                        rowValue(row, 'raison_decision'),
                        false,
                        { report: rowValue(row, 'raison_signalement') }
                    )}
                    onChange={() => onDecision()}
                    onError={onError}
                />
            )}
        </React.Fragment>
    ));
    return (
        <div className="matched-address">
            <h3>
                {address.raison === 'range' || address.raison === 'not_in_pr'
                    ? address.etiquette
                    : civics.join(', ')}{' '}
                {street} {postalCodes.get('')}
            </h3>
            {others.length > 0 && (
                <p>
                    {t('matchedAddressAttributes.samePoint')}{' '}
                    {others.map((other) => (
                        <WaButton
                            key={`${other.etiquette}-${other.odonyme}-${other.combinee}`}
                            size="s"
                            appearance="outlined"
                            onClick={() => onSelect(other)}
                        >
                            {label(other)} {other.odonyme}
                            {!other.combinee && ` ${t('matchedAddressAttributes.notCombined')}`}
                        </WaButton>
                    ))}
                </p>
            )}
            {address.id_provinc_meme_adresse?.length && (
                <details>
                    <summary>
                        {t('matchedAddressAttributes.sameAddressUnits', {
                            count: address.id_provinc_meme_adresse.length,
                        })}
                    </summary>
                    {address.id_provinc_meme_adresse.join(', ')}
                </details>
            )}
            {address.portes_a_verifier && (
                <p className="warning">{t('matchedAddressAttributes.doorsToCheck')}</p>
            )}
            {address.portes_distinctes && <p>{t('matchedAddressAttributes.distinctDoors')}</p>}
            {address.unites && (
                <details open>
                    <summary>
                        {t('matchedAddressAttributes.combinedAddresses', {
                            count: combinedUnits.length,
                        })}
                    </summary>
                    <ul>
                        {combinedUnits.map((unit) => (
                            <li key={unit}>
                                {unit && `${unit}-`}
                                {address.numero} {street} {postalCodes.get(unit)}{' '}
                                <small>{unitSources.get(unit)?.join(' ')}</small>
                            </li>
                        ))}
                    </ul>
                </details>
            )}
            {address.distance_rqa_m != null && (
                <p>
                    {t('matchedAddressAttributes.rqaPrDistance', {
                        distance: address.distance_rqa_m,
                    })}
                </p>
            )}
            {address.deplacable && (
                <p>
                    {address.deplacee
                        ? t('matchedAddressAttributes.moved')
                        : onRqaPoint && t('matchedAddressAttributes.onRqaPoint')}{' '}
                    {t('matchedAddressAttributes.dragMarker')}
                </p>
            )}
            {address.deplacee && !onRqaPoint && (
                <p className="warning">{t('matchedAddressAttributes.notReferenceRegistry')}</p>
            )}
            {address.osm_a_verifier && (
                <p className="warning">
                    {t('matchedAddressAttributes.osmToCheck', { distance: address.distance_osm_m })}
                </p>
            )}
            {address.deplacable &&
                address.osm === 'a_corriger' &&
                address.identifiant_unique_adresse &&
                address.osm_lon != null &&
                address.osm_lat != null && (
                    <WaButton
                        size="s"
                        appearance="outlined"
                        onClick={() =>
                            request('addresses.move', {
                                identifiant_unique_adresse: address.identifiant_unique_adresse,
                                lon: address.osm_lon,
                                lat: address.osm_lat,
                                accept: false,
                            })
                                .then(() => onDecision())
                                .catch((e: Error) => onError(e.message))
                        }
                    >
                        {t('matchedAddressAttributes.saveOsmPoint')}
                    </WaButton>
                )}
            {address.combinee && address.rqa_autre_terrain && (
                <p className="warning">{t('matchedAddressAttributes.rqaOtherLot')}</p>
            )}
            {address.combinee && address.decision === 'keep' && (
                <>
                    <p>{t('matchedAddressAttributes.kept')}</p>
                    <AddressDecisionMenu
                        address={{
                            source: 'pr',
                            id_provinc: address.id_provinc,
                            numero: address.numero,
                            odonyme: address.odonyme_pr ?? address.odonyme,
                        }}
                        title={t('matchedAddressAttributes.keptTitle')}
                        actions={['keep']}
                        saved={savedDecision(address.decision, true, address.raison_decision)}
                        onChange={(saved) =>
                            onDecision({
                                decision: saved?.action ?? null,
                                signalee: saved?.report ?? false,
                                raison_decision: saved?.reason ?? null,
                            })
                        }
                        onError={onError}
                    />
                </>
            )}
            {address.plusieurs_rues && address.osm === 'absente' && (
                <p className="error">{t('matchedAddressAttributes.onSeveralStreets')}</p>
            )}
            {address.point_hors_role && address.osm === 'absente' && (
                <p className="error">{t('matchedAddressAttributes.notOnUnitPoint')}</p>
            )}
            {address.combinee && address.ville_a_choisir?.length ? (
                <p className="error">
                    {t('matchedAddressAttributes.cityToChoose', {
                        discriminator: address.ville,
                        postalNames: address.ville_a_choisir.join(', '),
                    })}
                </p>
            ) : null}
            {address.combinee && combined.length === 1 && osmStatusText(address) && (
                <p>{t('matchedAddressAttributes.osmStatus', { status: osmStatusText(address) })}</p>
            )}
            {address.combinee && combined.length === 1 && missingOsmUnits(address)}
            {/* Each combined address on the point has its own OSM status. The open one has the marker to move its
                point: another one is opened by its button */}
            {address.combinee && combined.length > 1 && (
                <ul className="osm-statuses">
                    {combined.map((other) => (
                        <li key={`${other.id_provinc} ${label(other)}`}>
                            OSM{' '}
                            {other === address ? (
                                <strong>{label(other)}</strong>
                            ) : (
                                <button
                                    type="button"
                                    className="street-action"
                                    title={t('matchedAddressAttributes.openToMove')}
                                    onClick={() => onSelect(other)}
                                >
                                    {label(other)}
                                </button>
                            )}
                            :{' '}
                            {osmStatusText(other) ??
                                // A unit with its own point (see `RqaHorizontalUnits` in the api-server)
                                t('matchedAddressAttributes.unitWithOwnPoint')}
                            {missingOsmUnits(other)}
                            {osmActions(other).length > 0 && osmMenu(other)}
                        </li>
                    ))}
                </ul>
            )}
            {address.combinee && !address.id_provinc && address.identifiant_unique_adresse && (
                <AddressDecisionMenu
                    address={{
                        source: 'rqa',
                        identifiant_unique_adresse: address.identifiant_unique_adresse,
                    }}
                    title={t('matchedAddressAttributes.withoutPr')}
                    // Ignored instead (e.g. its building no longer exists), its reports are kept
                    actions={['accept_without_pr', 'ignore', 'report', 'report_mamh']}
                    saved={{
                        ...NO_DECISION,
                        action: 'accept_without_pr',
                        report: !!address.signalee,
                        report_mamh: !!address.signalee_mamh,
                        reason: address.raison_decision ?? null,
                        report_reason: address.raison_signalement ?? null,
                        report_mamh_reason: address.raison_signalement_mamh ?? null,
                    }}
                    // No longer accepted (ignored instead, or its decision cancelled): not combined, found again
                    // as such once the addresses are loaded
                    onChange={(saved) =>
                        onDecision(
                            saved?.action === 'accept_without_pr'
                                ? undefined
                                : {
                                      combinee: false,
                                      raison: 'not_in_pr',
                                      decision: saved?.action ?? null,
                                  }
                        )
                    }
                    onError={onError}
                />
            )}
            {/* An error seen on the imagery, which no source tells (e.g. its building no longer exists): the
                address is ignored, no longer combined, and its error reported to the MAMH; each of its RQA
                addresses is reported to the RQA under its source row. Not a RQA address, with its own menu. */}
            {address.combinee && address.id_provinc && !address.identifiant_unique_adresse && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title={t('matchedAddressAttributes.combinedError')}
                    actions={['ignore', 'report_mamh']}
                    saved={savedDecision(null, false, null, address.signalee_mamh, {
                        report_mamh: address.raison_signalement_mamh,
                    })}
                    // Ignored: not combined, found again as such once the addresses are loaded
                    onChange={(saved) =>
                        onDecision(
                            saved?.action === 'ignore'
                                ? { combinee: false, raison: 'ignored', decision: 'ignore' }
                                : undefined
                        )
                    }
                    onError={onError}
                />
            )}
            {address.combinee && address.unites_manquantes_rqa && (
                <p>
                    {t('matchedAddressAttributes.prUnitsMissing', {
                        units: address.unites_manquantes_rqa,
                    })}
                </p>
            )}
            {address.combinee && address.unites_manquantes_rqa && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title={t('matchedAddressAttributes.reportUnits')}
                    actions={['report']}
                    saved={savedDecision(null, address.signalee, null, false, {
                        report: address.raison_signalement,
                    })}
                    onChange={(saved) =>
                        onDecision({
                            signalee: saved?.report ?? false,
                            raison_signalement: saved?.report_reason ?? null,
                        })
                    }
                    onError={onError}
                />
            )}
            {address.combinee && address.decision === 'accept_rqa_street' && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title={t('matchedAddressAttributes.rqaStreet')}
                    actions={['accept_rqa_street']}
                    saved={savedDecision(address.decision, false, address.raison_decision)}
                    acceptedRqaId={address.rqa_accepte}
                    // No longer combined with it: missing in the RQA, found again as such once the addresses are
                    // loaded
                    onChange={(saved) =>
                        onDecision(
                            saved?.action === 'accept_rqa_street'
                                ? { raison_decision: saved.reason }
                                : { combinee: false, raison: 'not_in_rqa', decision: null }
                        )
                    }
                    onError={onError}
                />
            )}
            {address.combinee && address.decision === 'accept_out_of_sequence' && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title={t('matchedAddressAttributes.outOfSequence')}
                    actions={['accept_out_of_sequence']}
                    saved={savedDecision(address.decision, false, address.raison_decision)}
                    onChange={(saved) =>
                        onDecision({
                            decision: saved?.action ?? null,
                            raison_decision: saved?.reason ?? null,
                        })
                    }
                    onError={onError}
                />
            )}
            {address.combinee && address.decision === 'accept_rqa' && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title={t('matchedAddressAttributes.rqaPoint')}
                    actions={['accept_rqa']}
                    saved={savedDecision(address.decision, false, address.raison_decision)}
                    acceptedRqaId={address.rqa_accepte}
                    onChange={(saved) =>
                        onDecision({
                            decision: saved?.action ?? null,
                            raison_decision: saved?.reason ?? null,
                        })
                    }
                    onError={onError}
                />
            )}
            {combined.length === 1 && osmActions(address).length > 0 && osmMenu(address)}
            {!address.combinee && (
                <>
                    <p>
                        {t('matchedAddressAttributes.unmatched', {
                            reason: unmatchedReasonText(address.raison ?? ''),
                        })}
                    </p>
                    {address.rue_suggeree && (
                        <p>
                            {t('matchedAddressAttributes.suggestedStreet', {
                                street: address.rue_suggeree,
                            })}
                        </p>
                    )}
                    {address.rqa_candidat && (
                        <p>
                            {t('matchedAddressAttributes.rqaCandidate', {
                                distance: address.distance_rqa_candidat_m,
                                address: `${address.numero} ${address.rue_rqa_candidate}`,
                            })}
                        </p>
                    )}
                    {address.ignoree_auto && <p>{autoIgnoredReasonText()}</p>}
                    {address.unites_pr && (
                        <p>
                            {t('matchedAddressAttributes.prUnitRange', {
                                units: address.unites_pr,
                            })}
                            {address.unites_manquantes_rqa &&
                                ` ${t('matchedAddressAttributes.missingInRqa', { units: address.unites_manquantes_rqa })}`}
                        </p>
                    )}
                    {address.a_revalider && (
                        <p className="warning">
                            {revalidationText(address.sources_modifiees)}
                            {address.raison_decision &&
                                ` ${t('matchedAddressAttributes.decisionReason', { reason: address.raison_decision })}`}
                        </p>
                    )}
                    {address.avertissement_plage && (
                        <p className="warning">{rangeWarningText(address.avertissement_plage)}</p>
                    )}
                    {address.raison === 'not_in_pr' && address.identifiant_unique_adresse ? (
                        <AddressDecisionMenu
                            address={{
                                source: 'rqa',
                                identifiant_unique_adresse: address.identifiant_unique_adresse,
                            }}
                            title={t('matchedAddressAttributes.whatToDo')}
                            actions={[
                                'accept_without_pr',
                                'ignore',
                                'postpone',
                                'report',
                                'report_mamh',
                            ]}
                            otherUnits={otherUnitIds(address, samePoint).map((id) => ({
                                source: 'rqa',
                                identifiant_unique_adresse: id,
                            }))}
                            saved={savedDecision(
                                // Nothing is saved for an address ignored automatically: any decision can be taken
                                address.ignoree_auto ? null : address.decision,
                                address.signalee,
                                address.raison_decision,
                                address.signalee_mamh,
                                reportReasons(address)
                            )}
                            onChange={(saved) =>
                                onDecision({
                                    decision: saved?.action ?? null,
                                    signalee: saved?.report ?? false,
                                    signalee_mamh: saved?.report_mamh ?? false,
                                    raison_decision: saved?.reason ?? null,
                                    raison_signalement: saved?.report_reason ?? null,
                                    raison_signalement_mamh: saved?.report_mamh_reason ?? null,
                                })
                            }
                            onError={onError}
                        />
                    ) : address.raison === 'range' ? (
                        <RangeCandidates
                            idProvinc={address.id_provinc}
                            street={address.odonyme}
                            candidates={address.candidats ?? []}
                            onChange={() => onDecision()}
                            onError={onError}
                        />
                    ) : (
                        <AddressDecisionMenu
                            address={{
                                source: 'pr',
                                id_provinc: address.id_provinc,
                                numero: address.numero,
                                // The property registry street name of an address which was combined until
                                // it was ignored, the addresses not being loaded again yet
                                odonyme: address.odonyme_pr ?? address.odonyme,
                            }}
                            title={t('matchedAddressAttributes.whatToDo')}
                            actions={unmatchedActions(address)}
                            acceptedRqaId={address.rqa_candidat ?? rqaId}
                            saved={savedDecision(
                                address.decision,
                                address.signalee,
                                address.raison_decision,
                                address.signalee_mamh,
                                reportReasons(address)
                            )}
                            onChange={(saved) =>
                                onDecision({
                                    // No longer ignored by hand, or combined with its RQA address on another
                                    // street name: combined, found again as such once the addresses are loaded
                                    ...(((address.raison === 'ignored' &&
                                        saved?.action !== 'ignore') ||
                                        saved?.action === 'accept_rqa_street') && {
                                        combinee: true,
                                        raison: undefined,
                                    }),
                                    decision: saved?.action ?? null,
                                    signalee: saved?.report ?? false,
                                    signalee_mamh: saved?.report_mamh ?? false,
                                    raison_decision: saved?.reason ?? null,
                                    raison_signalement: saved?.report_reason ?? null,
                                    raison_signalement_mamh: saved?.report_mamh_reason ?? null,
                                })
                            }
                            onError={onError}
                        />
                    )}
                </>
            )}
            {sources?.street && (
                <ParsedStreetsTable
                    streets={[sources.street]}
                    sources={[t('sourceRowSummary.abbreviations.combined')]}
                    onOpen={() => onOpenStreet(address)}
                />
            )}
            {/* One row of each source per unit of a building: a long list */}
            {address.id_provinc_meme_batiment?.length ? (
                <details>
                    <summary>
                        {t('matchedAddressAttributes.sourceRows', { count: sourceRows.length })}
                    </summary>
                    {sourceRows}
                </details>
            ) : (
                sourceRows
            )}
        </div>
    );
};

export default MatchedAddressAttributes;
