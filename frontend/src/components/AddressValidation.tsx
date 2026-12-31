import React, { JSX } from 'react';
import type { Feature, FeatureCollection, Point } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import CopyGeojsonButton from './CopyGeojsonButton.js';
import { addressesInView } from './addressesInView.js';
import OsmMissingAddresses from './OsmMissingAddresses.js';
import OsmMissingAddressTags from './OsmMissingAddressTags.js';
import PrReportsSqlDialog from './PrReportsSqlDialog.js';
import { downloadGeojson } from './downloadGeojson.js';
import { nextAddress, southToNorth } from './nextAddress.js';
import { isSameAddress } from './samePointAddresses.js';
import { osmNodesToAdd } from './osmNodesToAdd.js';
import { osmTagCorrections } from './osmTagCorrections.js';
import { OSM_STATUSES_TO_CORRECT, otherValuesText } from './osmAddressStatus.js';
import { otherValueAddresses } from './otherValueAddresses.js';
import {
    autoIgnoredReasonText,
    revalidationText,
    unmatchedDecision,
    unmatchedReasonText,
} from './unmatchedReasons.js';
import type { AddressAction } from './AddressDecisionMenu.js';

type Props = {
    municipalityCode: number;
    municipalityName: string;
    /** Addresses in the map view (see `MatchedAddresses`), none below the minimum zoom */
    addresses?: FeatureCollection;
    /** Whether the map moved since `addresses` were loaded: they are not those in view */
    isViewLoading: boolean;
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
type ToValidate = { count: number; next: Feature<Point> | null };

/** Lists of the addresses not combined: without decision, then ignored, postponed and only reported (shown when not
 * empty); their titles are the `addressValidation.lists` translations, `unmatched` for the one without decision */
const LISTS: (AddressAction | null)[] = [null, 'ignore', 'postpone', 'report'];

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
 * mark when none of its addresses is left to validate, otherwise their number is shown and the one after the open
 * address opened.
 * The combined addresses on several OSM points (see `osmDuplicateAddresses`) are listed with their OSM points, to
 * correct in OSM: those of the whole municipality once its addresses are loaded, else those of the map view. So are
 * the combined addresses whose OSM address has another postal code, city or former municipality (see
 * `otherValueAddresses`).
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality
 * @param props.addresses Addresses in the map view, with `combinee`, `raison` and `code`
 * @param props.isViewLoading Whether the map moved since the addresses were loaded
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
    isViewLoading,
    onLocate,
    openAddress,
    onOpen,
    onDecisionChange,
    addressesVersion,
    onError,
}: Props): JSX.Element => {
    const { t } = useTranslation();
    // Number of addresses to validate in the whole municipality, with the version of the addresses it was asked
    // on: out of date after a decision
    const [checked, setChecked] = React.useState<{ version: number; count: number }>();
    const [checking, setChecking] = React.useState(false);
    const toValidateCount = checked?.version === addressesVersion ? checked.count : undefined;
    const checkMunicipality = () => {
        setChecking(true);
        request<ToValidate>('addresses.toValidate', { municipalityCode, open: openAddress })
            .then(({ count, next }) => {
                setChecked({ version: addressesVersion, count });
                if (next) {
                    onOpen(next);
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
            message: t('addressValidation.nodesCopied', {
                count: nodes.features.length,
                noPostcode: skipped.sans_code_postal,
                severalPostcodes: skipped.plusieurs_codes_postaux,
                cityToChoose: skipped.ville_a_choisir,
                severalPoints: skipped.plusieurs_points,
                distinctDoors: skipped.portes_distinctes,
                listTooLong: skipped.liste_trop_longue,
            }),
        };
    };
    const lists = React.useMemo(
        () =>
            LISTS.map((decision) => ({
                decision,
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
    // the open address is one of them: opening an address zooms in, and the view then holds only its neighbours. After
    // the last one, those of the view again: the first ones, out of the view, may have a decision since.
    const [toValidate, setToValidate] = React.useState<Feature<Point>[]>([]);
    const openNext = () => {
        // An address in view no longer among those to validate got a decision, or was corrected in OSM, since
        const isDone = (address: Feature<Point>) =>
            !!address.properties &&
            !!addresses?.features.some((feature) => isSameAddress(feature, address.properties!)) &&
            !toValidateInView.some((feature) => isSameAddress(feature, address.properties!));
        const isBrowsed =
            !!openAddress && toValidate.some((feature) => isSameAddress(feature, openAddress));
        let next = isBrowsed ? nextAddress(toValidate, openAddress, isDone) : undefined;
        if (!next) {
            const inView = southToNorth(toValidateInView);
            setToValidate(inView);
            next = nextAddress(inView, openAddress) ?? inView[0];
        }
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
    const otherValues = React.useMemo(
        () =>
            otherValueAddresses(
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
    // Those sent to OSM by the buttons: only the ones shown on the map
    const shownAddresses = React.useMemo(
        () => municipalityAddresses && addressesInView(municipalityAddresses),
        [municipalityAddresses]
    );
    // In the lists of the ignored and postponed addresses, the action is cancelled alone: the reports and the moved
    // point of the address are kept
    const undo = (feature: Feature<Point>, decision: AddressAction) => {
        const { id_provinc, numero, odonyme, identifiant_unique_adresse } =
            feature.properties ?? {};
        // A RQA address without property registry address has its decision on its RQA id
        const address = id_provinc
            ? { source: 'pr', id_provinc, numero, odonyme }
            : { source: 'rqa', identifiant_unique_adresse };
        request(decision === 'report' ? 'addresses.undoDecision' : 'addresses.undoAction', address)
            .then(onDecisionChange)
            .catch((e: Error) => onError(e.message));
    };
    // `decision`: the one of the list of the address, none in the list of those without decision (see `LISTS`)
    const item = (feature: Feature<Point>, decision: AddressAction | null) => {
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
        if (decision) {
            // Compact, as the streets of a `StreetList`: its reason below the address
            const note = ignoree_auto ? autoIgnoredReasonText() : raison_decision;
            return (
                <li key={key}>
                    {locate}
                    {/* A decided address is not on the map: opened in the side panel to change its decision or
                        its reports */}
                    <button type="button" className="street-action" onClick={() => onOpen(feature)}>
                        {t('common.open')}
                    </button>
                    {/* Nothing is saved for an address ignored automatically: nothing to cancel */}
                    {!ignoree_auto && (
                        <button
                            type="button"
                            className="street-action"
                            onClick={() => undo(feature, decision)}
                        >
                            {t('common.cancel')}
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
                    {unmatchedReasonText(raison)}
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
                {t('addressValidation.title', {
                    municipality: municipalityName,
                    code: municipalityCode,
                })}
                {toValidateCount === 0 && (
                    <span
                        className="combined-street-confirmed"
                        title={t('addressValidation.complete')}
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
                title={t('addressValidation.nextTitle')}
                onClick={openNext}
            >
                {t('addressValidation.next')}
            </WaButton>
            {/* The same addresses in the whole municipality, whatever the view: all its addresses are matched, which
                is long in a large one */}
            <WaButton
                size="s"
                appearance="outlined"
                loading={checking}
                title={t('addressValidation.nextInMunicipalityTitle')}
                onClick={checkMunicipality}
            >
                {t('addressValidation.nextInMunicipality')}
            </WaButton>
            {!!toValidateCount && (
                <p>{t('addressValidation.toValidate', { count: toValidateCount })}</p>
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
                {t('addressValidation.exportRqaReports')}
            </WaButton>
            {/* Points of the property registry units whose OSM address is accepted, for the corrected property
                registry of the Chaire Mobilité, not the MAMH one whose points are at the centroid of the lot */}
            <WaButton
                size="s"
                appearance="outlined"
                title={t('addressValidation.exportPrTitle')}
                onClick={() =>
                    downloadGeojson(
                        'addresses.prReportsGeojson',
                        municipalityCode,
                        `role-foncier-chaire-mobilite-signalements-${municipalityCode}.geojson`
                    ).catch((e: Error) => onError(e.message))
                }
            >
                {t('addressValidation.exportPr')}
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
                {t('addressValidation.exportMamhReports')}
            </WaButton>
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label={t('addressValidation.copyNodes')}
                title={t('addressValidation.copyNodesTitle')}
                build={nodesToCopy}
                onError={onError}
            />
            <OsmMissingAddresses
                municipalityCode={municipalityCode}
                addresses={shownAddresses}
                isViewLoading={isViewLoading}
                onSaved={onDecisionChange}
                onError={onError}
            />
            <WaButton
                size="s"
                appearance="outlined"
                title={t('addressValidation.loadMunicipalityTitle')}
                loading={loading}
                onClick={loadMunicipality}
            >
                {t('addressValidation.loadMunicipality')}
            </WaButton>
            {loaded?.version === addressesVersion && (
                <CopyGeojsonButton
                    addresses={loaded.addresses}
                    label={t('addressValidation.copyMunicipalityNodes')}
                    title={t('addressValidation.copyMunicipalityNodesTitle')}
                    build={nodesToCopy}
                    onError={onError}
                />
            )}
            <CopyGeojsonButton
                addresses={municipalityAddresses}
                label={t('addressValidation.copyCorrections')}
                title={t('addressValidation.copyCorrectionsTitle')}
                build={(view) => {
                    const { corrections, skipped } = osmTagCorrections(view);
                    return {
                        geojson: corrections,
                        message: t('addressValidation.correctionsCopied', {
                            count: corrections.features.length,
                            severalPostcodes: skipped,
                        }),
                    };
                }}
                onError={onError}
            />
            <OsmMissingAddressTags
                addresses={shownAddresses}
                isViewLoading={isViewLoading}
                onSaved={onDecisionChange}
                onError={onError}
            />
            {otherValues.length > 0 && (
                <>
                    <h3>
                        {t(
                            municipalityLoaded
                                ? 'addressValidation.otherValuesInMunicipality'
                                : 'addressValidation.otherValuesInView',
                            { count: otherValues.length }
                        )}
                    </h3>
                    <ul className="search-results decided-addresses">
                        {otherValues.map((feature) => {
                            const { etiquette, odonyme, osm_id } = feature.properties ?? {};
                            return (
                                <li key={`${odonyme} ${etiquette} ${osm_id}`}>
                                    <button type="button" onClick={() => onOpen(feature)}>
                                        {etiquette} {odonyme}
                                    </button>
                                    <small className="street-note">
                                        <a
                                            href={`https://www.openstreetmap.org/${osm_id}`}
                                            target="_blank"
                                            rel="noreferrer"
                                        >
                                            {osm_id}
                                        </a>{' '}
                                        {otherValuesText(feature.properties ?? {})}
                                    </small>
                                </li>
                            );
                        })}
                    </ul>
                </>
            )}
            {osmDuplicates.length > 0 && (
                <>
                    <h3>
                        {t(
                            municipalityLoaded
                                ? 'addressValidation.duplicatesInMunicipality'
                                : 'addressValidation.duplicatesInView',
                            { count: osmDuplicates.length }
                        )}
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
                <p>{t('addressValidation.zoomIn')}</p>
            ) : (
                <>
                    {lists
                        .filter(
                            ({ decision, features }) => decision === null || features.length > 0
                        )
                        .map(({ decision, features }) => (
                            <React.Fragment key={decision ?? 'unmatched'}>
                                <h3>
                                    {t(`addressValidation.lists.${decision ?? 'unmatched'}`, {
                                        count: features.length,
                                    })}
                                </h3>
                                <ul
                                    className={
                                        decision === null
                                            ? 'unmatched-addresses'
                                            : 'search-results decided-addresses'
                                    }
                                >
                                    {features.map((feature) => item(feature, decision))}
                                </ul>
                            </React.Fragment>
                        ))}
                </>
            )}
        </section>
    );
};

export default AddressValidation;
