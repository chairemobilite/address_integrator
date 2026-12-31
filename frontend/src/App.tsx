import React, { JSX } from 'react';
import type { FeatureCollection, Geometry } from 'geojson';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import WaSplitPanel from '@awesome.me/webawesome/dist/react/split-panel/index.js';
import WaTag from '@awesome.me/webawesome/dist/react/tag/index.js';

import ActionTimer from './components/ActionTimer.js';
import RequestActivity from './components/RequestActivity.js';
import AddressCounts from './components/AddressCounts.js';
import AddressValidation from './components/AddressValidation.js';
import MatchedAddressAttributes, {
    type MatchedAddress,
    useMatchedAddressSources,
} from './components/MatchedAddressAttributes.js';
import BilingualTerritories from './components/BilingualTerritories.js';
import CombinationErrorText, {
    type SelectedCombinationError,
} from './components/CombinationErrorText.js';
import CombinedStreets, { type FollowedChanges } from './components/CombinedStreets.js';
import { useDecisionComparison } from './components/useDecisionComparison.js';
import type { StreetDifference, StreetLocation } from './components/combinedStreetModels.js';
import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import MunicipalityReport from './components/MunicipalityReport.js';
import type { MovableAddress } from './components/MovableAddressMarker.js';
import { MIN_MUNICIPALITIES_ZOOM } from './components/MunicipalitiesInView.js';
import NextStreetToCorrect from './components/NextStreetToCorrect.js';
import type { DecisionChange } from './components/StreetDifferenceActions.js';
import OsmMismatchReasons from './components/OsmMismatchReasons.js';
import OtherStreetDifferences from './components/OtherStreetDifferences.js';
import { toggledGroupIds } from './components/streetGroup.js';
import { applyGroupDecisions, type GroupStreet } from './components/streetGroupDecisions.js';
import OsmStreetAttributes from './components/OsmStreetAttributes.js';
import RoadSegmentAttributes from './components/RoadSegmentAttributes.js';
import {
    combinedOnPoint,
    isSameAddress,
    samePointAddresses,
} from './components/samePointAddresses.js';
import type { ReplacedOsm } from './components/OsmDownloadControl.js';
import { replacedOsmText } from './components/replacedOsmText.js';
import { streetMunicipalityCodes } from './components/streetMapLocation.js';
import StreetSearch, { type StreetNameLocation } from './components/StreetSearch.js';
import { usePanelWidth } from './components/usePanelWidth.js';
import type { ValidationMode } from './components/ValidationModeControl.js';
import { request } from './socket.js';

/** localStorage keys of the left and right side panels widths in pixels */
const SIDE_PANEL_WIDTH_KEY = 'sidePanelWidth';
const STREETS_PANEL_WIDTH_KEY = 'streetsPanelWidth';
const DEFAULT_SIDE_PANEL_WIDTH = 352;
/** localStorage key of the selected municipalities, selected again when the page opens */
const MUNICIPALITIES_KEY = 'selectedMunicipalities';
/** localStorage key of the validation mode (streets or addresses), switched to again when the page opens */
const MODE_KEY = 'validationMode';

const App = (): JSX.Element => {
    const { t } = useTranslation();
    const [sidePanelWidth, onSidePanelReposition] = usePanelWidth(
        SIDE_PANEL_WIDTH_KEY,
        DEFAULT_SIDE_PANEL_WIDTH
    );
    const [streetsPanelWidth, onStreetsPanelReposition, streetsPanelRef] = usePanelWidth(
        STREETS_PANEL_WIDTH_KEY,
        DEFAULT_SIDE_PANEL_WIDTH
    );
    const [municipalities, setMunicipalities] = React.useState<Municipality[]>([]);
    // Boundaries of the municipalities selected since the page opened, by municipality code: an answer can arrive
    // after its municipality is removed
    const [boundaries, setBoundaries] = React.useState<Record<number, Geometry>>({});
    const [error, setError] = React.useState<string>();
    // Validation of the street names or of the addresses, switched from the map
    const [mode, setMode] = React.useState<ValidationMode>(() =>
        localStorage.getItem(MODE_KEY) === 'addresses' ? 'addresses' : 'streets'
    );
    // Matched address clicked on the map in the address validation, whose sources are shown on the left
    const [matchedAddress, setMatchedAddress] = React.useState<MatchedAddress>();
    // Incremented after a decision on an address, to load the addresses in view and its sources again
    const [addressesVersion, setAddressesVersion] = React.useState(0);
    // Addresses in the map view in the address validation, none below their minimum zoom
    const [viewAddresses, setViewAddresses] = React.useState<FeatureCollection>();
    // Whether the map moved since they were loaded: those of its view are loading
    const [isViewLoading, setIsViewLoading] = React.useState(false);
    const startViewMove = React.useCallback(() => setIsViewLoading(true), []);
    const loadView = React.useCallback((addresses: FeatureCollection | undefined) => {
        setViewAddresses(addresses);
        setIsViewLoading(false);
    }, []);
    // Other addresses on the point of the clicked address, hidden under it on the map
    const samePoint = matchedAddress
        ? (samePointAddresses(viewAddresses, matchedAddress) as MatchedAddress[])
        : [];
    // The sources of a combined address with those of the other combined addresses of its street on its point
    const matchedAddressSources = useMatchedAddressSources(
        combinedOnPoint(matchedAddress, samePoint),
        addressesVersion,
        setError
    );
    // After the addresses in view are loaded again (e.g. after a decision), the clicked address gets its new
    // properties (e.g. its OSM status), found by the properties identifying it (see `isSameAddress`)
    React.useEffect(
        () =>
            setMatchedAddress((address) => {
                const clicked = address as Record<string, unknown> | undefined;
                const same = viewAddresses?.features.find(
                    (feature) => clicked && isSameAddress(feature, clicked)
                );
                return same ? ({ ...address, ...same.properties } as MatchedAddress) : address;
            }),
        [viewAddresses]
    );
    // The open address when its point can be moved on the map, at its point in the view: the point of its property
    // registry unit, else the one of its RQA address
    const movableAddress = React.useMemo<MovableAddress | undefined>(() => {
        if (!matchedAddress?.deplacable) {
            return undefined;
        }
        const geometry = viewAddresses?.features.find((feature) =>
            isSameAddress(feature, matchedAddress as Record<string, unknown>)
        )?.geometry;
        if (geometry?.type !== 'Point') {
            return undefined;
        }
        const coordinates: [number, number] = [geometry.coordinates[0], geometry.coordinates[1]];
        const { id_provinc, identifiant_unique_adresse, numero, suffixe } = matchedAddress;
        // A civic suffix on its own RQA point is the address of its RQA address, already combined
        if (id_provinc && !suffixe) {
            const odonyme = matchedAddress.odonyme_pr ?? matchedAddress.odonyme;
            const id_provinc_meme_batiment = matchedAddress.id_provinc_meme_batiment ?? [];
            return {
                source: 'pr',
                coordinates,
                id_provinc,
                id_provinc_meme_batiment,
                numero,
                odonyme,
            };
        }
        return identifiant_unique_adresse
            ? // Without property registry address: accepted by its move
              { source: 'rqa', coordinates, identifiant_unique_adresse, accept: !id_provinc }
            : undefined;
    }, [matchedAddress, viewAddresses]);
    const incrementAddressesVersion = React.useCallback(
        () => setAddressesVersion((v) => v + 1),
        []
    );
    // Result of the last OSM download
    const [osmDownloaded, setOsmDownloaded] = React.useState<ReplacedOsm[]>();
    // Incremented after the difference of a street with the other source is ignored or no longer ignored
    const [ignoredVersion, setIgnoredVersion] = React.useState(0);
    const incrementIgnoredVersion = React.useCallback(() => setIgnoredVersion((v) => v + 1), []);
    // Incremented when the map is to compute the differing and combined streets again: after a decision not
    // followed by a combination, or after the combination
    const [comparedVersion, setComparedVersion] = React.useState(0);
    const incrementComparedVersion = React.useCallback(() => setComparedVersion((v) => v + 1), []);
    const recordCombination = React.useCallback(() => {
        incrementIgnoredVersion();
        incrementComparedVersion();
    }, []);
    // OSM download and differing streets after which the streets of each municipality were combined again
    const [followedChanges] = React.useState(() => new Map<number, FollowedChanges>());
    // After a RQRR / OSM difference is ignored or reported, or no longer: the streets are compared again, and
    // those of a municipality combined again when a street has no difference left (see `CombinedStreets`)
    // Keys of the street names differing between RQRR and OSM, by municipality code, found by the map, or after a decision
    const [differingKeys, setDifferingKeys] = React.useState<Record<number, string[]>>();
    const compareDecision = useDecisionComparison({
        municipalityCodes: municipalities.map((m) => m.code_int),
        isCombining: mode === 'streets',
        differingKeys,
        onDifferingKeys: setDifferingKeys,
        onCompared: incrementComparedVersion,
        onError: setError,
    });
    const recordDecision = React.useCallback(() => {
        incrementIgnoredVersion();
        compareDecision();
    }, [compareDecision]);
    // Incremented after the difference of the selected street is ignored or reported in its menu, after which
    // the next street to correct can be selected (see `NextStreetToCorrect`)
    const [decidedVersion, setDecidedVersion] = React.useState(0);
    const recordMenuDecision = React.useCallback(
        (change: DecisionChange) => {
            recordDecision();
            if (change === 'saved') {
                setDecidedVersion((v) => v + 1);
            }
        },
        [recordDecision]
    );
    // Incremented when the street is deselected on the map, to empty the details of the left panel
    const [deselectVersion, setDeselectVersion] = React.useState(0);
    // Street of the selected RQRR road segment or OSM street when not combined or combined with an error: the
    // streets panel shows its actions in the left panel
    const [streetWithError, setStreetWithError] = React.useState<SelectedCombinationError>();
    const [zoom, setZoom] = React.useState(0);
    const [selectingOnMap, setSelectingOnMap] = React.useState(false);
    // Id of the RQRR road segment clicked on the map or found by the street search
    const [segmentId, setSegmentId] = React.useState<number>();
    // Id of the OSM street clicked on the map, only one of the RQRR segment or the OSM street is selected
    const [osmStreetId, setOsmStreetId] = React.useState<number>();
    // Extent of the street found by the street search, fitted by the map
    // Sections of the street being split, colored on the map
    const [splitSections, setSplitSections] = React.useState<FeatureCollection>();
    // Left panel element for the details of the street to check clicked in the streets panel
    const [toCheckElement, setToCheckElement] = React.useState<HTMLDivElement | null>(null);
    // Property registry points of the street without RQRR segment shown from the streets panel of a municipality
    const [namedPrAddresses, setNamedPrAddresses] = React.useState<{
        municipalityCode: number;
        addresses: FeatureCollection;
    }>();
    // Streets to correct of the selected municipalities, found by the map, undefined while they are compared
    const [streetsToCorrect, setStreetsToCorrect] = React.useState<StreetDifference[]>();
    const [streetBounds, setStreetBounds] = React.useState<StreetNameLocation['bounds']>();
    // Point the map is centered on, keeping its zoom: the next address to validate
    const [focusPoint, setFocusPoint] = React.useState<[number, number]>();
    const canSelectOnMap = zoom >= MIN_MUNICIPALITIES_ZOOM;

    // Ids of the other streets of the source of the selected one, added to it by shift-clicks on the map
    const [groupIds, setGroupIds] = React.useState<number[]>([]);
    // Whether the selected streets are a group, on which an action applies to all of them: those reported or
    // ignored together, or those grouped in the menu of a right-click; not after a shift-click changed them
    const [isGrouped, setIsGrouped] = React.useState(false);
    // The streets reported or ignored with the selected one, as one correction, are selected with it
    const selectedStreet = React.useMemo(
        (): GroupStreet | undefined =>
            segmentId !== undefined
                ? { source: 'rqrr', id: segmentId }
                : osmStreetId !== undefined
                  ? { source: 'osm', id: osmStreetId }
                  : undefined,
        [segmentId, osmStreetId]
    );
    // Read by an answer received after the selection changed
    const latestSelection = React.useRef({ municipalities, selectedStreet });
    latestSelection.current = { municipalities, selectedStreet };
    React.useEffect(() => {
        setGroupIds([]);
        setIsGrouped(false);
        const street = selectedStreet;
        if (street === undefined || mode !== 'streets') {
            return;
        }
        // Ignore the group of a street replaced by a newer one
        let current = true;
        request<number[]>('rqrr.differenceGroup', street)
            .then((ids) => {
                if (current) {
                    setGroupIds(ids);
                    setIsGrouped(true);
                }
            })
            .catch((e: Error) => setError(e.message));
        return () => {
            current = false;
        };
    }, [selectedStreet, mode]);

    // No street is selected, and the details of the left panel are emptied
    const deselect = () => {
        setSegmentId(undefined);
        setOsmStreetId(undefined);
        setNamedPrAddresses(undefined);
        setStreetWithError(undefined);
        setDeselectVersion((v) => v + 1);
    };

    // The selected streets become a group, at once: those selected with the selected street then get the action
    // saved on it, if any (see `applyGroupDecisions`), and the comparisons are loaded again only in this case
    const groupSelection = () => {
        if (selectedStreet === undefined) {
            return;
        }
        setIsGrouped(true);
        applyGroupDecisions(selectedStreet, groupIds, false)
            .then((changed) => changed && recordDecision())
            .catch((e: Error) => {
                setIsGrouped(false);
                setError(e.message);
            });
    };

    // The selected street and those selected with it lose the action saved on the selected street, and are no
    // longer selected
    const deleteGroup = () => {
        if (selectedStreet === undefined) {
            return;
        }
        applyGroupDecisions(selectedStreet, [selectedStreet.id, ...groupIds], true)
            .then(() => {
                deselect();
                recordDecision();
            })
            .catch((e: Error) => setError(e.message));
    };

    // The street leaves the group of the selected street and loses the action saved for the group, kept by the
    // others; when it is the selected street, another street of the group is selected
    const removeFromGroup = (id: number) => {
        if (selectedStreet === undefined) {
            return;
        }
        const { source } = selectedStreet;
        applyGroupDecisions(selectedStreet, [id], true)
            .then(() => {
                if (id !== selectedStreet.id) {
                    setGroupIds((current) => current.filter((other) => other !== id));
                } else if (source === 'rqrr') {
                    selectSegment(groupIds[0]);
                } else {
                    selectOsmStreet(groupIds[0]);
                }
                recordDecision();
            })
            .catch((e: Error) => setError(e.message));
    };

    // With `add` (shift-click), the segment joins or leaves those selected with the selected segment
    const selectSegment = (id: number, add = false) => {
        if (add && selectedStreet?.source === 'rqrr') {
            setGroupIds((current) => toggledGroupIds(current, selectedStreet.id, id));
            setIsGrouped(false);
            return;
        }
        setSegmentId(id);
        setOsmStreetId(undefined);
        setNamedPrAddresses(undefined);
    };

    // With `add` (shift-click), the OSM street joins or leaves those selected with the selected OSM street
    const selectOsmStreet = (id: number, add = false) => {
        if (add && selectedStreet?.source === 'osm') {
            setGroupIds((current) => toggledGroupIds(current, selectedStreet.id, id));
            setIsGrouped(false);
            return;
        }
        setOsmStreetId(id);
        setSegmentId(undefined);
        setNamedPrAddresses(undefined);
    };

    // Select the OSM street and show the property registry points of a street without RQRR segment
    const locateStreet = (
        { osmId, prAddresses, bounds }: StreetLocation,
        municipalityCode: number
    ) => {
        if (osmId === undefined) {
            setSegmentId(undefined);
            setOsmStreetId(undefined);
        } else {
            selectOsmStreet(osmId);
        }
        setNamedPrAddresses({ municipalityCode, addresses: prAddresses });
        setStreetBounds(bounds);
    };

    // Select a segment of the street and fit the map to all its segments
    const selectStreet = (street: StreetNameLocation) => {
        selectSegment(street.segment_id);
        setStreetBounds(street.bounds);
    };

    // Ignore the street found for an address replaced by a newer click
    const lastStreetRequest = React.useRef(0);
    // RQRR street of the RQA street name of an address (none when unknown), the last one asked only
    const findAddressStreet = (
        address: MatchedAddress
    ): Promise<StreetNameLocation | undefined> => {
        const name = address.combinee
            ? address.odonyme
            : (address.odonyme_rqa ?? address.odonyme_section);
        const requestId = ++lastStreetRequest.current;
        if (!name) {
            return Promise.resolve(undefined);
        }
        return request<StreetNameLocation[]>('rqrr.streetNames', {
            municipalityCodes: [address.code],
            query: name,
        }).then((found) =>
            requestId === lastStreetRequest.current ? found.find((s) => s.name === name) : undefined
        );
    };
    // Select the address clicked on the map and the RQRR segments of its RQA street name, without moving the map
    const selectMatchedAddress = (address: MatchedAddress | undefined) => {
        setMatchedAddress(address);
        setSegmentId(undefined);
        if (!address) {
            ++lastStreetRequest.current;
            return;
        }
        findAddressStreet(address)
            .then((street) => street && selectSegment(street.segment_id))
            .catch((e: Error) => setError(e.message));
    };
    // Open the street of an address in the street validation, the map fitted to it
    const openAddressStreet = (address: MatchedAddress) =>
        findAddressStreet(address)
            .then((street) => {
                if (street) {
                    setMode('streets');
                    selectStreet(street);
                }
            })
            .catch((e: Error) => setError(e.message));

    // Select the differing RQRR segment or OSM street of a street and fit the map to all its differences
    const selectDifference = ({ source, id, bounds }: StreetDifference) => {
        if (source === 'rqrr') {
            selectSegment(id);
        } else {
            selectOsmStreet(id);
        }
        setStreetBounds(bounds);
    };

    const addMunicipality = (selected: Municipality) => {
        if (municipalities.some((m) => m.code_int === selected.code_int)) {
            return;
        }
        // Checked again on the current state: the saved municipalities are added before the first render
        setMunicipalities((current) =>
            current.some((m) => m.code_int === selected.code_int) ? current : [...current, selected]
        );
        setError(undefined);
        request<Geometry | null>('municipalities.boundary', selected.code_int)
            .then((geometry) => {
                if (geometry) {
                    setBoundaries((current) => ({ ...current, [selected.code_int]: geometry }));
                } else {
                    setError(t('app.noBoundary', { municipality: selected.name }));
                }
            })
            .catch((e: Error) => setError(e.message));
    };

    React.useEffect(() => {
        // A saved value which is not a list (e.g. edited by hand) is dropped: the page would not load
        let saved: unknown;
        try {
            saved = JSON.parse(localStorage.getItem(MUNICIPALITIES_KEY) ?? '[]');
        } catch {
            saved = undefined;
        }
        if (Array.isArray(saved)) {
            (saved as Municipality[]).forEach(addMunicipality);
        }
    }, []);

    // After the restore above, which reads the saved municipalities before this first save
    React.useEffect(() => {
        localStorage.setItem(MUNICIPALITIES_KEY, JSON.stringify(municipalities));
    }, [municipalities]);

    React.useEffect(() => localStorage.setItem(MODE_KEY, mode), [mode]);

    // Deselect the street of a removed municipality, except a RQRR segment whose other side is in a municipality
    // still selected: it stays on the map
    const deselectStreetOf = (code: number) => {
        if (selectedStreet === undefined) {
            return;
        }
        streetMunicipalityCodes(selectedStreet)
            .then((codes) => {
                const latest = latestSelection.current;
                const isOnMap = latest.municipalities.some(
                    (m) => m.code_int !== code && codes.includes(m.code_int)
                );
                if (latest.selectedStreet === selectedStreet && codes.includes(code) && !isOnMap) {
                    deselect();
                }
            })
            .catch((e: Error) => setError(e.message));
    };

    // What is open of the municipality is closed with it
    const removeMunicipality = (code: number) => {
        setMunicipalities((current) => current.filter((m) => m.code_int !== code));
        deselectStreetOf(code);
        setNamedPrAddresses((current) =>
            current?.municipalityCode === code ? undefined : current
        );
        setReportOf((current) => (current?.code_int === code ? undefined : current));
        if (matchedAddress?.code === code) {
            // Its street is not selected either when its answer arrives after
            ++lastStreetRequest.current;
            setMatchedAddress(undefined);
        }
    };

    /**
     * On the map, as in QGIS: a click selects only this municipality, a shift-click adds it to the selection
     * or removes it
     */
    const clickMunicipality = (clicked: Municipality, shift: boolean) => {
        const isSelected = municipalities.some((m) => m.code_int === clicked.code_int);
        if (shift) {
            return isSelected ? removeMunicipality(clicked.code_int) : addMunicipality(clicked);
        }
        municipalities
            .filter((m) => m.code_int !== clicked.code_int)
            .forEach((m) => removeMunicipality(m.code_int));
        addMunicipality(clicked);
    };

    // Municipality whose report is shown in place of the map
    const [reportOf, setReportOf] = React.useState<Municipality>();
    // The whole download is kept for `CombinedStreets`: another array would be a new download, after which the
    // streets are combined again
    const shownDownloads = (osmDownloaded ?? []).filter(({ municipalityCode }) =>
        municipalities.some((m) => m.code_int === municipalityCode)
    );
    return (
        <WaSplitPanel
            className="app"
            primary="start"
            positionInPixels={sidePanelWidth}
            onWaReposition={onSidePanelReposition}
        >
            <aside slot="start" className="side-panel">
                <RequestActivity />
                <h1>{t('app.title')}</h1>
                <WaDetails summary={t('app.municipalities', { count: municipalities.length })} open>
                    <div className="municipality-selection">
                        <MunicipalitySearch onSelect={addMunicipality} />
                        <WaButton
                            size="s"
                            variant={selectingOnMap && canSelectOnMap ? 'brand' : 'neutral'}
                            disabled={!canSelectOnMap}
                            title={
                                canSelectOnMap
                                    ? undefined
                                    : t('app.zoomToSelect', { zoom: MIN_MUNICIPALITIES_ZOOM })
                            }
                            onClick={() => setSelectingOnMap(!selectingOnMap)}
                        >
                            {selectingOnMap ? t('app.endSelection') : t('app.selectOnMap')}
                        </WaButton>
                    </div>
                    <div className="selected-municipalities">
                        {municipalities.map((m) => (
                            <WaTag
                                key={m.code_int}
                                withRemove
                                onWaRemove={() => removeMunicipality(m.code_int)}
                            >
                                {m.name} ({m.code_int})
                            </WaTag>
                        ))}
                    </div>
                    <div className="municipality-reports">
                        {municipalities.map((m) => (
                            <WaButton
                                key={m.code_int}
                                size="s"
                                appearance="outlined"
                                onClick={() => setReportOf(m)}
                            >
                                {t('app.report', { municipality: m.name })}
                            </WaButton>
                        ))}
                    </div>
                    <BilingualTerritories
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        onError={setError}
                    />
                </WaDetails>
                {mode === 'streets' && municipalities.length > 0 && (
                    <StreetSearch
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        onSelect={selectStreet}
                    />
                )}
                {mode === 'streets' && (
                    <>
                        <div ref={setToCheckElement} />
                        {osmStreetId !== undefined && (
                            <>
                                <OsmMismatchReasons
                                    source="osm"
                                    id={osmStreetId}
                                    groupIds={groupIds}
                                    isGrouped={isGrouped}
                                    osmStreetsVersion={osmDownloaded}
                                    onIgnoredChange={recordMenuDecision}
                                    onError={setError}
                                />
                                <OtherStreetDifferences
                                    source="osm"
                                    id={osmStreetId}
                                    osmStreetsVersion={osmDownloaded}
                                    ignoredVersion={ignoredVersion}
                                    onSelect={selectDifference}
                                    onIgnored={recordDecision}
                                    onError={setError}
                                />
                                <CombinationErrorText
                                    source="osm"
                                    id={osmStreetId}
                                    version={ignoredVersion}
                                    onFound={setStreetWithError}
                                    onError={setError}
                                />
                                <AddressCounts source="osm" id={osmStreetId} onError={setError} />
                                <OsmStreetAttributes streetId={osmStreetId} onError={setError} />
                            </>
                        )}
                        {segmentId !== undefined && (
                            <>
                                <OsmMismatchReasons
                                    source="rqrr"
                                    id={segmentId}
                                    groupIds={groupIds}
                                    isGrouped={isGrouped}
                                    osmStreetsVersion={osmDownloaded}
                                    onIgnoredChange={recordMenuDecision}
                                    onError={setError}
                                />
                                <OtherStreetDifferences
                                    source="rqrr"
                                    id={segmentId}
                                    osmStreetsVersion={osmDownloaded}
                                    ignoredVersion={ignoredVersion}
                                    onSelect={selectDifference}
                                    onIgnored={recordDecision}
                                    onError={setError}
                                />
                                <CombinationErrorText
                                    source="rqrr"
                                    id={segmentId}
                                    version={ignoredVersion}
                                    onFound={setStreetWithError}
                                    onError={setError}
                                />
                                <AddressCounts source="rqrr" id={segmentId} onError={setError} />
                            </>
                        )}
                        {segmentId !== undefined && (
                            <RoadSegmentAttributes
                                segmentId={segmentId}
                                onStreetSelect={selectStreet}
                                onError={setError}
                            />
                        )}
                    </>
                )}
                {mode === 'addresses' && matchedAddress && (
                    <MatchedAddressAttributes
                        // What is being entered for an address (a reason not saved, « all the units ») is not
                        // kept for the next one
                        key={[
                            matchedAddress.id_provinc,
                            matchedAddress.identifiant_unique_adresse,
                            matchedAddress.numero,
                            matchedAddress.etiquette,
                            matchedAddress.odonyme,
                        ].join('|')}
                        address={matchedAddress}
                        samePoint={samePoint}
                        onSelect={selectMatchedAddress}
                        onOpenStreet={openAddressStreet}
                        sources={matchedAddressSources}
                        onDecision={(decision) => {
                            setError(undefined);
                            // Another address may have been opened before the answer
                            setMatchedAddress((address) =>
                                address && isSameAddress({ properties: address }, matchedAddress)
                                    ? { ...address, ...decision }
                                    : address
                            );
                            incrementAddressesVersion();
                        }}
                        onError={setError}
                    />
                )}
                {shownDownloads.length > 0 && (
                    <p>
                        {t('app.osmDownloaded', {
                            counts: shownDownloads.map(replacedOsmText).join(', '),
                        })}
                    </p>
                )}
                {error && (
                    <p className="error app-error">
                        {error}{' '}
                        <WaButton size="s" appearance="plain" onClick={() => setError(undefined)}>
                            {t('common.close')}
                        </WaButton>
                    </p>
                )}
            </aside>
            <WaSplitPanel
                slot="end"
                className="app streets-split"
                primary="end"
                ref={streetsPanelRef}
                positionInPixels={streetsPanelWidth}
                onWaReposition={onStreetsPanelReposition}
            >
                <main slot="start" className="map-panel">
                    {/* Over the map, which keeps its view */}
                    {reportOf && (
                        <MunicipalityReport
                            municipalityCode={reportOf.code_int}
                            municipalityName={reportOf.name}
                            onClose={() => setReportOf(undefined)}
                            onError={setError}
                        />
                    )}
                    <MunicipalityMap
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        boundaries={municipalities.flatMap((m) => boundaries[m.code_int] ?? [])}
                        selectable={selectingOnMap && canSelectOnMap}
                        onMunicipalityClick={clickMunicipality}
                        onZoomChange={setZoom}
                        selectedSegmentId={segmentId}
                        onSegmentClick={selectSegment}
                        selectedOsmStreetId={osmStreetId}
                        onOsmStreetClick={selectOsmStreet}
                        groupIds={groupIds}
                        isGrouped={isGrouped}
                        onGroup={groupSelection}
                        onRemoveFromGroup={removeFromGroup}
                        onDeleteGroup={deleteGroup}
                        onDeselect={deselect}
                        focusBounds={streetBounds}
                        focusPoint={focusPoint}
                        splitSections={splitSections}
                        namedPrAddresses={namedPrAddresses?.addresses}
                        onOsmDownloaded={(replaced) => {
                            setError(undefined);
                            setOsmDownloaded(replaced);
                            incrementAddressesVersion();
                        }}
                        comparedVersion={comparedVersion}
                        mode={mode}
                        onModeChange={setMode}
                        onMatchedAddressClick={selectMatchedAddress}
                        matchedAddressRows={matchedAddressSources?.rows}
                        addressesVersion={addressesVersion}
                        movableAddress={movableAddress}
                        onAddressMoved={(moved) => {
                            setError(undefined);
                            // Accepted by its move: combined, found again as such once the addresses are loaded
                            setMatchedAddress(
                                (address) =>
                                    address &&
                                    (moved.source === 'rqa' && moved.accept
                                        ? {
                                              ...address,
                                              combinee: true,
                                              raison: undefined,
                                              decision: 'accept_without_pr',
                                          }
                                        : address)
                            );
                            incrementAddressesVersion();
                        }}
                        onAddressesMoveStart={startViewMove}
                        onAddressesLoaded={loadView}
                        onStreetsToCorrectLoaded={setStreetsToCorrect}
                        onDifferingKeysLoaded={setDifferingKeys}
                        onError={setError}
                    />
                </main>
                <aside slot="end" className="side-panel">
                    <ActionTimer onError={setError} />
                    {mode === 'addresses' &&
                        municipalities.map((m) => (
                            <AddressValidation
                                key={m.code_int}
                                municipalityCode={m.code_int}
                                municipalityName={m.name}
                                addresses={viewAddresses}
                                isViewLoading={isViewLoading}
                                onLocate={setStreetBounds}
                                openAddress={matchedAddress}
                                // Centered without zooming in: the next ones are in the same view
                                onOpen={(address) => {
                                    const [longitude, latitude] = address.geometry.coordinates;
                                    setFocusPoint([longitude, latitude]);
                                    selectMatchedAddress(address.properties as MatchedAddress);
                                }}
                                onDecisionChange={incrementAddressesVersion}
                                addressesVersion={addressesVersion}
                                onError={setError}
                            />
                        ))}
                    {mode === 'streets' && municipalities.length > 0 && (
                        <NextStreetToCorrect
                            streets={streetsToCorrect}
                            selected={selectedStreet}
                            decidedVersion={decidedVersion}
                            onSelect={selectDifference}
                        />
                    )}
                    {mode === 'streets' &&
                        municipalities.map((m) => (
                            <CombinedStreets
                                key={m.code_int}
                                municipalityCode={m.code_int}
                                municipalityName={m.name}
                                onSelect={selectStreet}
                                onSelectDifference={selectDifference}
                                onLocate={(location) => locateStreet(location, m.code_int)}
                                onSectionsChange={setSplitSections}
                                ignoredVersion={ignoredVersion}
                                osmDownloaded={osmDownloaded}
                                differingKeys={differingKeys?.[m.code_int]}
                                followedChanges={followedChanges}
                                onCombinedChange={recordCombination}
                                deselectVersion={deselectVersion}
                                selectedKey={
                                    streetWithError?.municipalityCode === m.code_int
                                        ? streetWithError.key
                                        : undefined
                                }
                                detailsElement={toCheckElement}
                                onError={setError}
                            />
                        ))}
                </aside>
            </WaSplitPanel>
        </WaSplitPanel>
    );
};

export default App;
