import React from 'react';

import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

import { request } from '../socket.js';
import { UNMATCHED_REASONS } from './unmatchedReasons.js';
import AttributesTable from './AttributesTable.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';

/**
 * Address of the address validation, combined or not, from the properties of its map point (see
 * `MatchedAddresses`). `odonyme` is the RQA street name of a combined address, else the property registry one.
 */
export type MatchedAddress = {
    id_provinc: string;
    numero: number;
    odonyme: string;
    combinee: boolean;
    /** Why the address is not combined (see `UNMATCHED_REASONS`) */
    raison?: string;
    /** Distance between the RQA and property registry points, in meters */
    distance_rqa_m?: number | null;
};

/** Row of a source of the matched address, as returned by `addresses.matchedAttributes` */
export type SourceRow = {
    source: 'combined' | 'pr' | 'pr_address' | 'rqa' | 'dgeq';
    /** `[column, value]` pairs in the table column order */
    attributes: [string, unknown][];
    /** `[longitude, latitude]` of the property registry unit and of the RQA addresses */
    coordinates: [number, number] | null;
};

const SUMMARIES: Record<SourceRow['source'], string> = {
    combined: 'Rue combinée',
    pr: 'Unité du rôle foncier',
    pr_address: 'Adresse du rôle foncier',
    rqa: 'Adresse RQA',
    dgeq: 'Adresse DGEQ',
};

/** Street names and rows of the sources of a matched address, as returned by `addresses.matchedAttributes` */
export type MatchedAddressSources = {
    /** Parsed names of the combined street (corrected, i.e. homogenized), the RQA and the DGEQ */
    streets: { source: 'combined' | 'rqa' | 'dgeq'; street: ParsedStreet }[];
    rows: SourceRow[];
};

const STREET_SOURCES: Record<MatchedAddressSources['streets'][number]['source'], string> = {
    combined: 'Combinée',
    rqa: 'RQA',
    dgeq: 'DGEQ',
};

/**
 * Street names and rows of the sources of a matched address, undefined while loading
 * @param address Matched address clicked on the map, none when no address is selected
 * @param onError Called with the message of a failed request
 */
export const useMatchedAddressSources = (
    address: MatchedAddress | undefined,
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
    }, [address?.id_provinc, address?.numero, address?.odonyme, onError]);
    return sources;
};

/**
 * Button ignoring an address not combined, with an optional reason
 * @param props.address Address not combined
 * @param props.onIgnored Called after the address is ignored
 * @param props.onError Called with the message of a failed request
 */
const IgnoreAddress = ({
    address,
    onIgnored,
    onError,
}: {
    address: MatchedAddress;
    onIgnored: () => void;
    onError: (message: string) => void;
}): React.JSX.Element => {
    const [reason, setReason] = React.useState('');
    const ignore = () =>
        request('addresses.ignore', {
            id_provinc: address.id_provinc,
            numero: address.numero,
            odonyme: address.odonyme,
            reason,
        })
            .then(onIgnored)
            .catch((e: Error) => onError(e.message));
    return (
        <div className="ignore-address">
            <WaInput
                size="s"
                placeholder="Raison (optionnelle)"
                value={reason}
                onInput={(e) => setReason((e.target as HTMLInputElement).value)}
            />
            <WaButton size="s" variant="danger" onClick={ignore}>
                Ignorer
            </WaButton>
        </div>
    );
};

/**
 * Parsed street names and attributes of the combined street and of each source of an address of the address
 * validation, one table per row, with the button ignoring the address when it is not combined
 * @param props.address Address clicked on the map
 * @param props.sources Street names and rows of the address (see `useMatchedAddressSources`), undefined while
 * loading
 * @param props.onIgnored Called after the address is ignored
 * @param props.onError Called with the message of a failed request
 */
const MatchedAddressAttributes = ({
    address,
    sources,
    onIgnored,
    onError,
}: {
    address: MatchedAddress;
    sources?: MatchedAddressSources;
    onIgnored: () => void;
    onError: (message: string) => void;
}): React.JSX.Element => (
    <>
        <h3>
            {address.numero} {address.odonyme}
        </h3>
        {address.distance_rqa_m != null && <p>Distance RQA–PR : {address.distance_rqa_m} m</p>}
        {!address.combinee && (
            <>
                <p>Non combinée : {UNMATCHED_REASONS[address.raison ?? ''] ?? address.raison}</p>
                <IgnoreAddress address={address} onIgnored={onIgnored} onError={onError} />
            </>
        )}
        {sources && sources.streets.length > 0 && (
            <ParsedStreetsTable
                streets={sources.streets.map(({ street }) => street)}
                sources={sources.streets.map(({ source }) => STREET_SOURCES[source])}
            />
        )}
        {sources?.rows.map((row, index) => (
            <AttributesTable
                key={index}
                summary={SUMMARIES[row.source]}
                attributes={row.attributes}
            />
        ))}
    </>
);

export default MatchedAddressAttributes;
