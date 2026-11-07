import React, { JSX } from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import CopyGeojsonButton from './CopyGeojsonButton.js';
import PrReportsSqlDialog from './PrReportsSqlDialog.js';
import { downloadGeojson } from './downloadGeojson.js';
import { osmNodesToAdd } from './osmNodesToAdd.js';
import { osmTagCorrections } from './osmTagCorrections.js';
import { UNMATCHED_REASONS } from './unmatchedReasons.js';
import type { AddressAction } from './AddressDecisionMenu.js';

type Props = {
    municipalityCode: number;
    municipalityName: string;
    /** Addresses in the map view (see `MatchedAddresses`), none below the minimum zoom */
    addresses?: FeatureCollection;
    /** Called with `[west, south, east, north]` of an address clicked in the list */
    onLocate: (bounds: [number, number, number, number]) => void;
    /** Called after the decision on an ignored or postponed address is cancelled */
    onDecisionChange: () => void;
    onError: (message: string) => void;
};

/** Lists of the addresses not combined: without decision, then ignored and postponed (shown when not empty) */
const LISTS: { decision: AddressAction | null; title: string }[] = [
    { decision: null, title: 'Non combinées' },
    { decision: 'ignore', title: 'Ignorées' },
    { decision: 'postpone', title: 'Reportées' },
];

/** Point addresses of the municipality not combined with this decision taken by hand (none when null), by street and
 * civic number */
const unmatchedAddresses = (
    addresses: FeatureCollection | undefined,
    municipalityCode: number,
    decision: AddressAction | null
): Feature<Point>[] =>
    (addresses?.features ?? [])
        .filter(
            (feature): feature is Feature<Point> =>
                feature.properties?.combinee === false &&
                (feature.properties.decision ?? null) === decision &&
                feature.properties.code === municipalityCode &&
                feature.geometry.type === 'Point'
        )
        .sort(
            (a, b) =>
                String(a.properties?.odonyme).localeCompare(String(b.properties?.odonyme)) ||
                a.properties?.numero - b.properties?.numero
        );

/**
 * Address validation of a municipality, shown in the side panel instead of the street names validation: the
 * property registry addresses in the map view not combined yet, by street and civic number, and those ignored or
 * postponed by hand, whose decision can be cancelled
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.addresses Addresses in the map view, with `combinee`, `raison` and `code`
 * @param props.onLocate Called with the bounds of an address clicked in the list
 * @param props.onDecisionChange Called after a decision is cancelled
 * @param props.onError Called with the message of a failed request
 */
const AddressValidation = ({
    municipalityCode,
    municipalityName,
    addresses,
    onLocate,
    onDecisionChange,
    onError,
}: Props): JSX.Element => {
    const lists = React.useMemo(
        () =>
            LISTS.map(({ decision, title }) => ({
                decision,
                title,
                features: unmatchedAddresses(addresses, municipalityCode, decision),
            })),
        [addresses, municipalityCode]
    );
    const municipalityAddresses = React.useMemo<FeatureCollection | undefined>(
        () =>
            addresses && {
                ...addresses,
                features: addresses.features.filter((f) => f.properties?.code === municipalityCode),
            },
        [addresses, municipalityCode]
    );
    const undo = (feature: Feature<Point>) => {
        const { id_provinc, numero, odonyme, identifiant_unique_adresse } =
            feature.properties ?? {};
        // A RQA address without property registry address has its decision on its RQA id
        const address = id_provinc
            ? { source: 'pr', id_provinc, numero, odonyme }
            : { source: 'rqa', identifiant_unique_adresse };
        request('addresses.undoDecision', address)
            .then(onDecisionChange)
            .catch((e: Error) => onError(e.message));
    };
    const item = (feature: Feature<Point>, decided: boolean) => {
        const { numero, odonyme, raison, raison_decision, id_provinc, a_revalider } =
            feature.properties ?? {};
        const [longitude, latitude] = feature.geometry.coordinates;
        return (
            <li
                key={`${id_provinc ?? feature.properties?.identifiant_unique_adresse} ${numero} ${odonyme}`}
            >
                <button
                    type="button"
                    onClick={() => onLocate([longitude, latitude, longitude, latitude])}
                >
                    {numero} {odonyme}
                </button>{' '}
                <small>
                    {decided ? raison_decision : (UNMATCHED_REASONS[raison] ?? raison)}
                    {/* A postponed address whose source changed since is listed again, with the reason of the
                        postponement */}
                    {a_revalider &&
                        ` · reportée, à revalider${raison_decision ? ` (${raison_decision})` : ''}`}
                </small>
                {decided && (
                    <>
                        {' '}
                        <WaButton size="s" appearance="plain" onClick={() => undo(feature)}>
                            Annuler
                        </WaButton>
                    </>
                )}
            </li>
        );
    };

    return (
        <section>
            <h2>
                Adresses de {municipalityName} ({municipalityCode})
            </h2>
            {/* Found automatically: the RQA numeric civic suffixes, which are units, and the invalid ones */}
            <WaButton
                size="s"
                appearance="outlined"
                onClick={() =>
                    downloadGeojson(
                        'rqa.reportsGeojson',
                        municipalityCode,
                        `rqa-signalements-${municipalityCode}.geojson`
                    ).catch((e: Error) => onError(e.message))
                }
            >
                Exporter les signalements RQA (GeoJSON)
            </WaButton>
            {/* Points of the property registry units whose OSM address is accepted, for the corrected property
                registry of the Chaire Mobilité, not the MAMH one whose points are at the centroid of the lot */}
            <WaButton
                size="s"
                appearance="outlined"
                title="Pour le rôle foncier corrigé de la Chaire Mobilité, pas celui du MAMH (points aux centroïdes des terrains)"
                onClick={() =>
                    downloadGeojson(
                        'addresses.prReportsGeojson',
                        municipalityCode,
                        `role-foncier-chaire-mobilite-signalements-${municipalityCode}.geojson`
                    ).catch((e: Error) => onError(e.message))
                }
            >
                Exporter le rôle foncier Chaire Mobilité à corriger
            </WaButton>
            <PrReportsSqlDialog municipalityCode={municipalityCode} onError={onError} />
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label="Copier les adresses à ajouter dans OSM"
                title="Adresses absentes d'OSM sans entrée OSM proche, à coller comme nœuds dans iD"
                build={(view) => {
                    const { nodes, skipped } = osmNodesToAdd(view);
                    return {
                        geojson: nodes,
                        message:
                            `${nodes.features.length} adresses copiées ; sans code postal : ${skipped.sans_code_postal}, ` +
                            `plusieurs codes postaux : ${skipped.plusieurs_codes_postaux}, ` +
                            `sur plusieurs points : ${skipped.plusieurs_points}`,
                    };
                }}
                onError={onError}
            />
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label="Copier les corrections d'adresses OSM"
                title="Code postal et ville manquants des adresses OSM à compléter, à coller dans iD sur les mêmes éléments"
                build={(view) => {
                    const { corrections, skipped } = osmTagCorrections(view);
                    return {
                        geojson: corrections,
                        message: `${corrections.features.length} corrections copiées ; plusieurs codes postaux : ${skipped}`,
                    };
                }}
                onError={onError}
            />
            {addresses === undefined ? (
                <p>Zoomer davantage pour voir les adresses.</p>
            ) : (
                <>
                    {lists
                        .filter(
                            ({ decision, features }) => decision === null || features.length > 0
                        )
                        .map(({ decision, title, features }) => (
                            <React.Fragment key={title}>
                                <h3>
                                    {title} dans la vue ({features.length})
                                </h3>
                                <ul className="unmatched-addresses">
                                    {features.map((feature) => item(feature, decision !== null))}
                                </ul>
                            </React.Fragment>
                        ))}
                </>
            )}
        </section>
    );
};

export default AddressValidation;
