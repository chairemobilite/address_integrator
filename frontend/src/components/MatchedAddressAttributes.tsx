import React from 'react';

import { request } from '../socket.js';
import AddressDecisionMenu, { type AddressAction, savedDecision } from './AddressDecisionMenu.js';
import { UNMATCHED_REASONS } from './unmatchedReasons.js';
import { osmStatusText, type OsmAddressStatus } from './osmAddressStatus.js';
import AttributesTable from './AttributesTable.js';
import RangeCandidates, { RANGE_WARNINGS, type RangeCandidate } from './RangeCandidates.js';
import {
    rowValue,
    SOURCE_ABBREVIATIONS,
    sortedSourceRows,
    sourcesByUnit,
    rqaPostalCodesByUnit,
} from './sourceRowSummary.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';

/**
 * Address of the address validation, combined or not, from the properties of its map point (see
 * `MatchedAddresses`). `odonyme` is the RQA street name of a combined address, else the property registry one.
 */
export type MatchedAddress = OsmAddressStatus & {
    id_provinc: string;
    numero: number;
    odonyme: string;
    combinee: boolean;
    /** Municipality code */
    code: number;
    /** RQA street name with this civic number on the street of an address not combined */
    odonyme_rqa?: string;
    /** Property registry street name of a combined address, in the key of its decision */
    odonyme_pr?: string;
    /** RQA units of a combined address, comma separated, each one a combined address on the same point */
    unites?: string;
    /** Why the address is not combined (see `UNMATCHED_REASONS`) */
    raison?: string;
    /** Decision taken by hand on an address not combined, with its reason */
    decision?: AddressAction | null;
    raison_decision?: string | null;
    /** Whether the correction of an address not combined is to report to the RQA */
    signalee?: boolean;
    /** Units in the numeric civic letters of a property registry address not combined, comma separated */
    unites_pr?: string | null;
    /** Units of `unites_pr` missing in the RQA at this civic number, comma separated */
    unites_manquantes_rqa?: string | null;
    /** Distance between the RQA and property registry points, in meters */
    distance_rqa_m?: number | null;
    /** Label on the map, e.g. the civic number range `7 à 19` */
    etiquette?: string;
    /** Civic numbers of a property registry range missing in the RQA, to keep by hand */
    candidats?: RangeCandidate[];
    /** Why a property registry range is not handled (see `RANGE_WARNINGS`) */
    avertissement_plage?: string | null;
};

/** Row of a source of the matched address, as returned by `addresses.matchedAttributes` */
export type SourceRow = {
    source: 'combined' | 'pr' | 'pr_address' | 'rqa' | 'dgeq';
    /** `[column, value]` pairs in the table column order */
    attributes: [string, unknown][];
    /** `[longitude, latitude]` of the property registry unit and of the RQA addresses */
    coordinates: [number, number] | null;
};

/** Combined street name and rows of the sources of a matched address, as returned by `addresses.matchedAttributes` */
export type MatchedAddressSources = {
    /** Parsed corrected (homogenized) name of the combined street */
    street: ParsedStreet | null;
    rows: SourceRow[];
};

/**
 * Combined street name and rows of the sources of a matched address, undefined while loading
 * @param address Matched address clicked on the map, none when no address is selected
 * @param version Incremented after a decision on an address, to load the sources again
 * @param onError Called with the message of a failed request
 */
export const useMatchedAddressSources = (
    address: MatchedAddress | undefined,
    version: number,
    onError: (message: string) => void
): MatchedAddressSources | undefined => {
    const [sources, setSources] = React.useState<MatchedAddressSources>();

    React.useEffect(() => {
        setSources(undefined);
        if (!address) {
            return;
        }
        // Ignore responses of addresses replaced by a newer one
        let current = true;
        request<MatchedAddressSources>('addresses.matchedAttributes', address)
            .then((found) => current && setSources(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [
        address?.id_provinc,
        address?.numero,
        address?.odonyme,
        address?.odonyme_rqa,
        version,
        onError,
    ]);
    return sources;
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
 * validation, one table per row, with the menu of the decision on the address when it is not combined and on each
 * RQA address with a civic suffix to validate or report (see `rqaCorrection`)
 * @param props.address Address clicked on the map
 * @param props.sources Combined street name and rows of the address (see `useMatchedAddressSources`), undefined while
 * loading
 * @param props.onDecision Called after a decision is saved or cancelled, with the decision on the address itself
 * when it changed (not on one of its RQA rows)
 * @param props.onError Called with the message of a failed request
 */
const MatchedAddressAttributes = ({
    address,
    sources,
    onDecision,
    onError,
}: {
    address: MatchedAddress;
    sources?: MatchedAddressSources;
    onDecision: (
        decision?: Pick<MatchedAddress, 'decision' | 'signalee' | 'raison_decision'>
    ) => void;
    onError: (message: string) => void;
}): React.JSX.Element => {
    const street = sources?.street?.original ?? address.odonyme;
    const unitSources = sourcesByUnit(sources?.rows ?? []);
    const postalCodes = rqaPostalCodesByUnit(sources?.rows ?? []);
    // The OSM address farther than the tolerance of the combined point can be the right point: the property registry point is then wrong
    const canAcceptOsm =
        address.combinee &&
        !!address.osm_id &&
        address.decision !== 'keep' &&
        (address.osm === 'a_corriger' || address.decision === 'accept_osm');
    return (
        <div className="matched-address">
            <h3>
                {address.raison === 'range' ? address.etiquette : address.numero} {street}{' '}
                {postalCodes.get('')}
            </h3>
            {address.unites && (
                <details open>
                    {/* The property registry address, without unit, is combined with the units */}
                    <summary>Adresses combinées ({address.unites.split(', ').length + 1})</summary>
                    <ul>
                        {['', ...address.unites.split(', ')].map((unit) => (
                            <li key={unit}>
                                {unit && `${unit}-`}
                                {address.numero} {street} {postalCodes.get(unit)}{' '}
                                <small>{unitSources.get(unit)?.join(' ')}</small>
                            </li>
                        ))}
                    </ul>
                </details>
            )}
            {address.distance_rqa_m != null && <p>Distance RQA–PR : {address.distance_rqa_m} m</p>}
            {address.combinee && address.decision === 'keep' && (
                <p>Conservée à la main dans une plage PR : absente du RQA, signalée au RQA</p>
            )}
            {address.combinee && osmStatusText(address) && <p>OSM : {osmStatusText(address)}</p>}
            {canAcceptOsm && (
                <AddressDecisionMenu
                    address={{
                        source: 'pr',
                        id_provinc: address.id_provinc,
                        numero: address.numero,
                        odonyme: address.odonyme_pr ?? address.odonyme,
                    }}
                    title="Le point OSM est-il le bon ?"
                    actions={['accept_osm']}
                    saved={savedDecision(address.decision, false, address.raison_decision)}
                    acceptedOsmId={address.osm_accepte ?? address.osm_id}
                    onChange={(saved) =>
                        onDecision({
                            decision: saved?.action ?? null,
                            raison_decision: saved?.reason ?? null,
                        })
                    }
                    onError={onError}
                />
            )}
            {!address.combinee && (
                <>
                    <p>
                        Non combinée : {UNMATCHED_REASONS[address.raison ?? ''] ?? address.raison}
                    </p>
                    {address.unites_pr && (
                        <p>
                            Plage d'unités PR : {address.unites_pr}
                            {address.unites_manquantes_rqa &&
                                ` (absentes du RQA : ${address.unites_manquantes_rqa})`}
                        </p>
                    )}
                    {address.avertissement_plage && (
                        <p className="warning">
                            {RANGE_WARNINGS[address.avertissement_plage] ??
                                address.avertissement_plage}
                        </p>
                    )}
                    {address.raison === 'range' ? (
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
                                odonyme: address.odonyme,
                            }}
                            title="Que faire de cette adresse ?"
                            actions={
                                address.unites_manquantes_rqa
                                    ? ['ignore', 'postpone', 'report']
                                    : ['ignore', 'postpone']
                            }
                            saved={savedDecision(
                                address.decision,
                                address.signalee,
                                address.raison_decision
                            )}
                            onChange={(saved) =>
                                onDecision({
                                    decision: saved?.action ?? null,
                                    signalee: saved?.report ?? false,
                                    raison_decision: saved?.reason ?? null,
                                })
                            }
                            onError={onError}
                        />
                    )}
                </>
            )}
            {sources?.street && (
                <ParsedStreetsTable streets={[sources.street]} sources={['Combinée']} />
            )}
            {sortedSourceRows(sources?.rows ?? [], street).map(({ row, summary }, index) => (
                <React.Fragment key={index}>
                    <AttributesTable
                        summary={
                            <>
                                {summary} <small>{SOURCE_ABBREVIATIONS[row.source]}</small>
                                {row.source === 'rqa' && rqaCorrection(row) && (
                                    <>
                                        {' '}
                                        <em className="original-address">
                                            original : {rowValue(row, 'numero_municipal')}{' '}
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
                    {row.source === 'rqa' && rqaCorrection(row) && (
                        <AddressDecisionMenu
                            address={{
                                source: 'rqa',
                                identifiant_unique_adresse: rowValue(
                                    row,
                                    'identifiant_unique_adresse'
                                ),
                            }}
                            title={`Suffixe RQA « ${rowValue(row, 'numero_municipal_suffixe')} » : que faire ?`}
                            actions={
                                rqaCorrection(row) === 'invalid'
                                    ? ['unit', 'suffix', 'ignore', 'postpone', 'report']
                                    : ['report']
                            }
                            saved={savedDecision(
                                rowValue(row, 'decision'),
                                rowValue(row, 'signalee'),
                                rowValue(row, 'raison_decision')
                            )}
                            onChange={() => onDecision()}
                            onError={onError}
                        />
                    )}
                </React.Fragment>
            ))}
        </div>
    );
};

export default MatchedAddressAttributes;
