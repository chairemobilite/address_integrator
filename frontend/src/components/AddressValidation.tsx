import React, { JSX } from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import CopyGeojsonButton from './CopyGeojsonButton.js';
import PrReportsSqlDialog from './PrReportsSqlDialog.js';
import { downloadGeojson } from './downloadGeojson.js';
import { nextAddress, southToNorth } from './nextAddress.js';
import { isSameAddress } from './samePointAddresses.js';
import { osmNodesToAdd } from './osmNodesToAdd.js';
import { osmTagCorrections } from './osmTagCorrections.js';
import { OSM_STATUSES_TO_CORRECT } from './osmAddressStatus.js';
import {
    AUTO_IGNORED_REASON,
    UNMATCHED_REASONS,
    revalidationText,
    unmatchedDecision,
} from './unmatchedReasons.js';
import type { AddressAction } from './AddressDecisionMenu.js';

type Props = {
    municipalityCode: number;
    municipalityName: string;
    /** Addresses in the map view (see `MatchedAddresses`), none below the minimum zoom */
    addresses?: FeatureCollection;
    /** Called with `[west, south, east, north]` of an address clicked in the list */
    onLocate: (bounds: [number, number, number, number]) => void;
    /** Properties of the address open in the side panel, if any */
    openAddress?: Record<string, unknown>;
    /** Called with the address to open (its panel and its point on the map) */
    onOpen: (address: Feature<Point>) => void;
    /** Called after the decision on an ignored or postponed address is cancelled */
    onDecisionChange: () => void;
    /** Incremented after a decision on an address: a check of the whole municipality made before is out of date */
    addressesVersion: number;
    onError: (message: string) => void;
};

/** Addresses of a municipality left to validate (see `ToValidate` in the api-server) */
type ToValidate = { count: number; first: Feature<Point> | null };

/** Lists of the addresses not combined: without decision, then ignored, postponed and only reported (shown when not
 * empty) */
const LISTS: { decision: AddressAction | null; title: string }[] = [
    { decision: null, title: 'Non combinées' },
    { decision: 'ignore', title: 'Ignorées' },
    { decision: 'postpone', title: 'Reportées' },
    { decision: 'report', title: 'Signalées' },
];

/** Point addresses of the municipality not combined with this decision taken by hand (see `unmatchedDecision`, none
 * when null), by street and civic number */
const unmatchedAddresses = (
    addresses: FeatureCollection | undefined,
    municipalityCode: number,
    decision: AddressAction | null
): Feature<Point>[] =>
    (addresses?.features ?? [])
        .filter(
            (feature): feature is Feature<Point> =>
                feature.properties?.combinee === false &&
                unmatchedDecision(feature.properties) === decision &&
                feature.properties.code === municipalityCode &&
                feature.geometry.type === 'Point'
        )
        .sort(
            (a, b) =>
                String(a.properties?.odonyme).localeCompare(String(b.properties?.odonyme)) ||
                a.properties?.numero - b.properties?.numero
        );

/** Combined point addresses of the municipality on several OSM points without entrance (`osm_doublons`, see
 * `osm_match` in the api-server), to correct in OSM by hand, by street and civic number */
const osmDuplicateAddresses = (
    addresses: FeatureCollection | undefined,
    municipalityCode: number
): Feature<Point>[] => {
    const label = ({ properties }: Feature<Point>) =>
        `${properties?.odonyme} ${properties?.etiquette}`;
    return (addresses?.features ?? [])
        .filter(
            (feature): feature is Feature<Point> =>
                feature.properties?.osm === 'doublon_osm' &&
                feature.properties.code === municipalityCode &&
                feature.geometry.type === 'Point'
        )
        .sort((a, b) => label(a).localeCompare(label(b), 'fr', { numeric: true }));
};

/**
 * Address validation of a municipality, shown in the side panel instead of the street names validation: the
 * property registry addresses in the map view not combined yet, by street and civic number, and those ignored,
 * postponed or reported in compact lists: by hand, whose decision can be cancelled, or ignored automatically (see
 * `AUTO_IGNORED_REASON`). The whole municipality is checked on demand, whatever the view: its title has a check
 * mark when none of its addresses is left to validate, otherwise their number is shown and the first one opened.
 * The combined addresses on several OSM points (see `osmDuplicateAddresses`) are listed with their OSM points, to
 * correct in OSM: those of the whole municipality once its addresses are loaded, else those of the map view.
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.addresses Addresses in the map view, with `combinee`, `raison` and `code`
 * @param props.onLocate Called with the bounds of an address clicked in the list
 * @param props.openAddress Properties of the address open in the side panel
 * @param props.onOpen Called with the next address to validate to open
 * @param props.onDecisionChange Called after a decision is cancelled
 * @param props.addressesVersion Incremented after a decision on an address
 * @param props.onError Called with the message of a failed request
 */
const AddressValidation = ({
    municipalityCode,
    municipalityName,
    addresses,
    onLocate,
    openAddress,
    onOpen,
    onDecisionChange,
    addressesVersion,
    onError,
}: Props): JSX.Element => {
    // Number of addresses to validate in the whole municipality, with the version of the addresses it was asked
    // on: out of date after a decision
    const [checked, setChecked] = React.useState<{ version: number; count: number }>();
    const [checking, setChecking] = React.useState(false);
    const toValidateCount = checked?.version === addressesVersion ? checked.count : undefined;
    const checkMunicipality = () => {
        setChecking(true);
        request<ToValidate>('addresses.toValidate', municipalityCode)
            .then(({ count, first }) => {
                setChecked({ version: addressesVersion, count });
                if (first) {
                    onOpen(first);
                }
            })
            .catch((e: Error) => onError(e.message))
            .finally(() => setChecking(false));
    };
    // Addresses of the whole municipality, loaded on demand to copy those to add in OSM, with the version of the
    // addresses they were loaded on: out of date after a decision
    const [loaded, setLoaded] = React.useState<{ version: number; addresses: FeatureCollection }>();
    const [loading, setLoading] = React.useState(false);
    React.useEffect(() => setLoaded(undefined), [municipalityCode]);
    const loadMunicipality = () => {
        setLoading(true);
        request<FeatureCollection>('addresses.matchedInMunicipality', municipalityCode)
            .then((addresses) => setLoaded({ version: addressesVersion, addresses }))
            .catch((e: Error) => onError(e.message))
            .finally(() => setLoading(false));
    };
    // Nodes to add in OSM of the addresses of the map view or of the whole municipality, with the numbers of
    // addresses left out in the message
    const nodesToCopy = (toCopy: FeatureCollection) => {
        const { nodes, skipped } = osmNodesToAdd(toCopy);
        return {
            geojson: nodes,
            message:
                `${nodes.features.length} adresses copiées ; sans code postal : ${skipped.sans_code_postal}, ` +
                `plusieurs codes postaux : ${skipped.plusieurs_codes_postaux}, ` +
                `sur plusieurs points : ${skipped.plusieurs_points}, ` +
                `liste de numéros de plus de 255 caractères, à ajouter à la main : ${skipped.liste_trop_longue}`,
        };
    };
    const lists = React.useMemo(
        () =>
            LISTS.map(({ decision, title }) => ({
                decision,
                title,
                features: unmatchedAddresses(addresses, municipalityCode, decision),
            })),
        [addresses, municipalityCode]
    );
    // Addresses to validate in the map view: those not combined without decision, and the combined ones to correct
    // in OSM by hand (see `OSM_STATUSES_TO_CORRECT`) or whose OSM address is to check (`osm_a_verifier`)
    const toValidateInView = React.useMemo(
        () => [
            ...lists[0].features,
            ...(addresses?.features ?? []).filter(
                (feature): feature is Feature<Point> =>
                    feature.properties?.combinee === true &&
                    (OSM_STATUSES_TO_CORRECT.includes(feature.properties.osm) ||
                        feature.properties.osm_a_verifier === true) &&
                    feature.properties.code === municipalityCode &&
                    feature.geometry.type === 'Point'
            ),
        ],
        [lists, addresses, municipalityCode]
    );
    // Addresses to validate when the button was first clicked, from south to north, browsed by the next clicks while
    // the open address is one of them: opening an address zooms in, and the view then holds only its neighbours
    const [toValidate, setToValidate] = React.useState<Feature<Point>[]>([]);
    const openNext = () => {
        const list =
            openAddress && toValidate.some((feature) => isSameAddress(feature, openAddress))
                ? toValidate
                : southToNorth(toValidateInView);
        setToValidate(list);
        // An address in view no longer among those to validate got a decision, or was corrected in OSM, since
        const isDone = (address: Feature<Point>) =>
            !!address.properties &&
            !!addresses?.features.some((feature) => isSameAddress(feature, address.properties!)) &&
            !toValidateInView.some((feature) => isSameAddress(feature, address.properties!));
        const next = nextAddress(list, openAddress, isDone);
        if (next) {
            onOpen(next);
        }
    };
    // Of the whole municipality once its addresses are loaded, else of the map view
    const municipalityLoaded = loaded?.version === addressesVersion;
    const osmDuplicates = React.useMemo(
        () =>
            osmDuplicateAddresses(
                municipalityLoaded ? loaded?.addresses : addresses,
                municipalityCode
            ),
        [municipalityLoaded, loaded, addresses, municipalityCode]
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
        const {
            numero,
            etiquette,
            odonyme,
            raison,
            raison_decision,
            id_provinc,
            a_revalider,
            sources_modifiees,
            ignoree_auto,
        } = feature.properties ?? {};
        const [longitude, latitude] = feature.geometry.coordinates;
        // Its civic number with its civic suffix and its unit (2-38, 38A): each one is an address of its own
        const label = etiquette ?? numero;
        const key = `${id_provinc ?? feature.properties?.identifiant_unique_adresse} ${label} ${odonyme}`;
        const locate = (
            <button
                type="button"
                onClick={() => onLocate([longitude, latitude, longitude, latitude])}
            >
                {label} {odonyme}
            </button>
        );
        if (decided) {
            // Compact, as the streets of a `StreetList`: its reason below the address
            const note = ignoree_auto ? AUTO_IGNORED_REASON : raison_decision;
            return (
                <li key={key}>
                    {locate}
                    {/* A decided address is not on the map: opened in the side panel to change its decision or
                        its reports */}
                    <button type="button" className="street-action" onClick={() => onOpen(feature)}>
                        Ouvrir
                    </button>
                    {/* Nothing is saved for an address ignored automatically: nothing to cancel */}
                    {!ignoree_auto && (
                        <button
                            type="button"
                            className="street-action"
                            onClick={() => undo(feature)}
                        >
                            Annuler
                        </button>
                    )}
                    {note && <small className="street-note">{note}</small>}
                </li>
            );
        }
        return (
            <li key={key}>
                {locate}{' '}
                <small>
                    {UNMATCHED_REASONS[raison] ?? raison}
                    {/* A postponed or ignored address whose source changed since is listed again, with the reason
                        of the decision */}
                    {a_revalider &&
                        ` · ${revalidationText(sources_modifiees)}${raison_decision ? ` (${raison_decision})` : ''}`}
                </small>
            </li>
        );
    };

    return (
        <section className="address-validation">
            <h2>
                Adresses de {municipalityName} ({municipalityCode})
                {toValidateCount === 0 && (
                    <span
                        className="combined-street-confirmed"
                        title="Aucune adresse à valider dans la municipalité"
                    >
                        {' ✓'}
                    </span>
                )}
            </h2>
            {/* The next address to validate of the map view (see `toValidateInView`), after the open one */}
            <WaButton
                size="s"
                variant="brand"
                disabled={!toValidateInView.length && !toValidate.length}
                title="Prochaine adresse non combinée et sans décision, ou à corriger dans OSM, dans la vue"
                onClick={openNext}
            >
                Prochaine adresse à valider
            </WaButton>
            {/* The same addresses in the whole municipality, whatever the view: all its addresses are matched, which
                is long in a large one */}
            <WaButton
                size="s"
                appearance="outlined"
                loading={checking}
                title="Adresses non combinées et sans décision, ou à corriger dans OSM, dans toute la municipalité, peu importe la vue (long pour une grande municipalité)"
                onClick={checkMunicipality}
            >
                Prochaine dans toute la municipalité
            </WaButton>
            {!!toValidateCount && (
                <p>Adresses à valider dans la municipalité : {toValidateCount}</p>
            )}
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
            {/* Errors of the property registry addresses reported by hand, for the MAMH which produces it */}
            <WaButton
                size="s"
                appearance="outlined"
                onClick={() =>
                    downloadGeojson(
                        'addresses.mamhReportsGeojson',
                        municipalityCode,
                        `role-foncier-mamh-signalements-${municipalityCode}.geojson`
                    ).catch((e: Error) => onError(e.message))
                }
            >
                Exporter les signalements MAMH (GeoJSON)
            </WaButton>
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label="Copier les adresses à ajouter dans OSM"
                title="Adresses absentes d'OSM sans entrée OSM proche, à coller comme nœuds dans iD"
                build={nodesToCopy}
                onError={onError}
            />
            <WaButton
                size="s"
                appearance="outlined"
                title="Toutes les adresses de la municipalité, quelle que soit la vue de la carte : long dans une grande municipalité"
                loading={loading}
                onClick={loadMunicipality}
            >
                Charger toutes les adresses de la municipalité à ajouter dans OSM
            </WaButton>
            {loaded?.version === addressesVersion && (
                <CopyGeojsonButton
                    addresses={loaded.addresses}
                    label="Copier toutes les adresses à ajouter dans OSM (municipalité)"
                    title="Adresses de toute la municipalité absentes d'OSM sans entrée OSM proche, à coller comme nœuds dans iD"
                    build={nodesToCopy}
                    onError={onError}
                />
            )}
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label="Copier les corrections d'adresses OSM"
                title="Code postal, ville et unités manquants des adresses OSM à compléter, à coller dans iD sur les mêmes éléments"
                build={(view) => {
                    const { corrections, skipped } = osmTagCorrections(view);
                    return {
                        geojson: corrections,
                        message: `${corrections.features.length} corrections copiées ; plusieurs codes postaux : ${skipped}`,
                    };
                }}
                onError={onError}
            />
            {osmDuplicates.length > 0 && (
                <>
                    <h3>
                        Doublons OSM à corriger dans{' '}
                        {municipalityLoaded ? 'la municipalité' : 'la vue'} ({osmDuplicates.length})
                    </h3>
                    <ul className="search-results decided-addresses">
                        {osmDuplicates.map((feature) => {
                            const { etiquette, odonyme, osm_doublons } = feature.properties ?? {};
                            return (
                                <li key={`${odonyme} ${etiquette}`}>
                                    <button type="button" onClick={() => onOpen(feature)}>
                                        {etiquette} {odonyme}
                                    </button>
                                    <small className="street-note">
                                        {(osm_doublons as string[] | undefined)?.map((osmId) => (
                                            <React.Fragment key={osmId}>
                                                <a
                                                    href={`https://www.openstreetmap.org/${osmId}`}
                                                    target="_blank"
                                                    rel="noreferrer"
                                                >
                                                    {osmId}
                                                </a>{' '}
                                            </React.Fragment>
                                        ))}
                                    </small>
                                </li>
                            );
                        })}
                    </ul>
                </>
            )}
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
                                <ul
                                    className={
                                        decision === null
                                            ? 'unmatched-addresses'
                                            : 'search-results decided-addresses'
                                    }
                                >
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
