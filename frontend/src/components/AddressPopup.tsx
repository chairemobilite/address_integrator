import React from 'react';
import { Popup } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';

import i18n from '../i18n.js';
import { unmatchedReasonText } from './unmatchedReasons.js';
import { osmStatusText, type OsmAddressStatus } from './osmAddressStatus.js';
import { rqaVersionMonth } from './sourceRowDates.js';

/** Clicked or hovered address point: its source and its GeoJSON properties */
export type ClickedAddress = {
    longitude: number;
    latitude: number;
    /** `matched`: address combined from several sources, `unmatched`: not yet (see `MatchedAddresses`) */
    source: 'rqa' | 'rqa_removed' | 'pr' | 'matched' | 'unmatched' | 'osm';
    properties: Record<string, unknown>;
};

/**
 * Properties shown, in this order (see the `get_street_addresses_geojson` functions), whose labels are the
 * `addressPopup.labels` translations
 */
const PROPERTIES: Record<ClickedAddress['source'], string[]> = {
    rqa: ['numero', 'unite', 'odonyme', 'code_postal', 'identifiant_unique_adresse'],
    rqa_removed: [
        'adresse',
        'code_postal',
        'premiere_version',
        'derniere_version',
        'version_suivante',
        'date_fin',
        'remplacee',
        'identifiant_unique_adresse',
    ],
    pr: ['adresses', 'odonyme', 'section', 'distance_m', 'liaison', 'id_provinc'],
    matched: ['sources', 'rue', 'unites', 'code_postal', 'distance_rqa_m', 'osm'],
    unmatched: ['sources', 'raison'],
    osm: ['housenumber', 'unit', 'street', 'postcode', 'city', 'osm_id'],
};

/** Sources having the civic number on the street of an address combined or not */
const addressSources = (properties: Record<string, unknown>, combined: boolean): string =>
    [
        // A RQA address without property registry address has no unit
        properties.id_provinc ? i18n.t('addressPopup.propertyRegistry') : undefined,
        combined || properties.odonyme_rqa ? 'RQA' : undefined,
        properties.dgeq ? 'DGEQ' : undefined,
    ]
        .filter((source) => source !== undefined)
        .join(', ') +
    (combined && !properties.logements ? ` ${i18n.t('addressPopup.noDwellings')}` : '');

/** Properties which are versions of the RQA */
const VERSION_PROPERTIES = ['premiere_version', 'derniere_version', 'version_suivante'];

/** Value of a property: yes or no for a boolean, the month of a version of the RQA */
const formatValue = (key: string, value: unknown): string =>
    typeof value === 'boolean'
        ? i18n.t(value ? 'addressPopup.yes' : 'addressPopup.no')
        : VERSION_PROPERTIES.includes(key)
          ? rqaVersionMonth(String(value))
          : String(value);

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
    const { t } = useTranslation();
    const matched: Record<string, unknown> = {
        ...address.properties,
        sources: addressSources(address.properties, true),
        osm: osmStatusText(address.properties as OsmAddressStatus),
    };
    const properties =
        address.source === 'matched'
            ? matched
            : address.source === 'unmatched'
              ? {
                    ...address.properties,
                    sources: addressSources(address.properties, false),
                    raison: unmatchedReasonText(String(address.properties.raison)),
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
                    ? `${properties.etiquette ?? properties.numero} ${properties.rue ?? properties.odonyme}`
                    : t(`addressPopup.titles.${address.source}`)}
            </strong>
            <table>
                <tbody>
                    {PROPERTIES[address.source]
                        .filter((key) => properties[key] != null && properties[key] !== '')
                        .map((key) => (
                            <tr key={key}>
                                <th>{t(`addressPopup.labels.${address.source}.${key}`)}</th>
                                <td>{formatValue(key, properties[key])}</td>
                            </tr>
                        ))}
                </tbody>
            </table>
        </Popup>
    );
};

export default AddressPopup;
