import React from 'react';
import { Popup } from 'react-map-gl/maplibre';

import { UNMATCHED_REASONS } from './unmatchedReasons.js';

/** Clicked or hovered address point: its source and its GeoJSON properties */
export type ClickedAddress = {
    longitude: number;
    latitude: number;
    /** `matched`: address combined from several sources, `unmatched`: not yet (see `MatchedAddresses`) */
    source: 'rqa' | 'pr' | 'matched' | 'unmatched';
    properties: Record<string, unknown>;
};

/** Labels of the properties shown, in this order (see the `get_street_addresses_geojson` functions) */
const LABELS: Record<ClickedAddress['source'], Record<string, string>> = {
    rqa: {
        numero: 'Numéro',
        unite: 'Unité',
        odonyme: 'Odonyme',
        code_postal: 'Code postal',
        identifiant_unique_adresse: 'Identifiant',
    },
    pr: {
        adresses: 'Adresses',
        odonyme: 'Odonyme',
        section: 'Section liée',
        distance_m: 'Distance (m)',
        liaison: 'Liaison',
        id_provinc: 'id_provinc',
    },
    matched: {
        sources: 'Sources',
        rue: 'Rue',
        distance_rqa_m: 'Distance RQA–PR (m)',
    },
    unmatched: {
        raison: 'Non combinée',
    },
};

const TITLES: Record<ClickedAddress['source'], string> = {
    rqa: 'Adresse RQA',
    pr: 'Unité du rôle foncier',
    matched: 'Adresse combinée',
    unmatched: 'Adresse non combinée',
};

/** Sources of a matched address, from its `dgeq` and `logements` properties */
const matchedSources = (properties: Record<string, unknown>): string =>
    ['Rôle foncier', 'RQA', properties.dgeq ? 'DGEQ' : undefined]
        .filter((source) => source !== undefined)
        .join(', ') + (properties.logements ? '' : ' (sans logements)');

/** Value of a property, `oui`/`non` for a boolean */
const formatValue = (value: unknown): string =>
    typeof value === 'boolean' ? (value ? 'oui' : 'non') : String(value);

/**
 * Popup of the properties of a clicked RQA address or property registry unit, or of a hovered matched address,
 * the empty ones omitted. Must be a child of the react-map-gl `Map`.
 * @param props.address Clicked or hovered address point
 * @param props.onClose Called when the popup is closed, none for a hovered address (no close button)
 */
const AddressPopup = ({
    address,
    onClose,
}: {
    address: ClickedAddress;
    onClose?: () => void;
}): React.JSX.Element => {
    const properties =
        address.source === 'matched'
            ? { ...address.properties, sources: matchedSources(address.properties) }
            : address.source === 'unmatched'
              ? {
                    ...address.properties,
                    raison: UNMATCHED_REASONS[String(address.properties.raison)],
                }
              : address.properties;
    return (
        <Popup
            longitude={address.longitude}
            latitude={address.latitude}
            onClose={onClose}
            closeButton={onClose !== undefined}
            closeOnClick={false}
            maxWidth="320px"
            // A hovered address gets a compact and translucent popup
            className={onClose ? 'address-popup' : 'address-popup address-popup-hover'}
        >
            <strong>
                {address.source === 'matched' || address.source === 'unmatched'
                    ? `${properties.numero} ${properties.rue ?? properties.odonyme}`
                    : TITLES[address.source]}
            </strong>
            <table>
                <tbody>
                    {Object.entries(LABELS[address.source])
                        .filter(([key]) => properties[key] != null && properties[key] !== '')
                        .map(([key, label]) => (
                            <tr key={key}>
                                <th>{label}</th>
                                <td>{formatValue(properties[key])}</td>
                            </tr>
                        ))}
                </tbody>
            </table>
        </Popup>
    );
};

export default AddressPopup;
