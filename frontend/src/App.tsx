import React, { JSX } from 'react';
import type { FeatureCollection, Geometry } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import WaSplitPanel from '@awesome.me/webawesome/dist/react/split-panel/index.js';
import WaTag from '@awesome.me/webawesome/dist/react/tag/index.js';

import AddressCounts from './components/AddressCounts.js';
import AddressValidation from './components/AddressValidation.js';
import MatchedAddressAttributes, {
    type MatchedAddress,
    useMatchedAddressSources,
} from './components/MatchedAddressAttributes.js';
import BilingualTerritories from './components/BilingualTerritories.js';
import CombinedStreets from './components/CombinedStreets.js';
import type { StreetDifference, StreetLocation } from './components/combinedStreetModels.js';
import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import MunicipalityReport from './components/MunicipalityReport.js';
import type { MovableAddress } from './components/MovableAddressMarker.js';
import { MIN_MUNICIPALITIES_ZOOM } from './components/MunicipalitiesInView.js';
import OsmMismatchReasons from './components/OsmMismatchReasons.js';
import { toggledGroupIds } from './components/streetGroup.js';
import OsmStreetAttributes from './components/OsmStreetAttributes.js';
import RoadSegmentAttributes from './components/RoadSegmentAttributes.js';
import {
    combinedOnPoint,
    isSameAddress,
    samePointAddresses,
} from './components/samePointAddresses.js';
import type { ReplacedOsm } from './components/OsmDownloadControl.js';
import { replacedOsmText } from './components/replacedOsmText.js';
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
    const [sidePanelWidth, onSidePanelReposition] = usePanelWidth(
        SIDE_PANEL_WIDTH_KEY,
        DEFAULT_SIDE_PANEL_WIDTH
    );
    const [streetsPanelWidth, onStreetsPanelReposition, streetsPanelRef] = usePanelWidth(
        STREETS_PANEL_WIDTH_KEY,
        DEFAULT_SIDE_PANEL_WIDTH
    );
    const [municipalities, setMunicipalities] = React.useState<Municipality[]>([]);
    // Boundaries of the selected municipalities, by municipality code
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
    // Other addresses on the point of the clicked address, hidden under it on the map
    const samePoint = matchedAddress
        ? (samePointAddresses(viewAddresses, matchedAddress) as MatchedAddress[])
        : [];
    // The sources of a combined address with those of the other combined addresses on its point
    const matchedAddressSources = useMatchedAddressSources(
        combinedOnPoint(matchedAddress, samePoint),
        addressesVersion,
        setError
    );
    // After the addresses in view are loaded again (e.g. after a decision), the clicked address gets its new
    // properties (e.g. its OSM status), found by its unit, civic number, label and whether it is combined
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
            return { source: 'pr', coordinates, id_provinc, numero, odonyme };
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
    // Incremented when the street is deselected on the map, to empty the details of the left panel
    const [deselectVersion, setDeselectVersion] = React.useState(0);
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
    // Property registry points of the street without RQRR segment shown from the streets panel
    const [namedPrAddresses, setNamedPrAddresses] = React.useState<FeatureCollection>();
    const [streetBounds, setStreetBounds] = React.useState<StreetNameLocation['bounds']>();
    // Point the map is centered on, keeping its zoom: the next address to validate
    const [focusPoint, setFocusPoint] = React.useState<[number, number]>();
    const canSelectOnMap = zoom >= MIN_MUNICIPALITIES_ZOOM;

    // Ids of the other streets of the source of the selected one, added to it by shift-clicks on the map: an action
    // on the difference of the selected street applies to all of them
    const [groupIds, setGroupIds] = React.useState<number[]>([]);
    // The streets reported or ignored with the selected one, as one correction, are selected with it
    const selectedStreet = React.useMemo(
        (): { source: 'rqrr' | 'osm'; id: number } | undefined =>
            segmentId !== undefined
                ? { source: 'rqrr', id: segmentId }
                : osmStreetId !== undefined
                  ? { source: 'osm', id: osmStreetId }
                  : undefined,
        [segmentId, osmStreetId]
    );
    React.useEffect(() => {
        setGroupIds([]);
        const street = selectedStreet;
        if (street === undefined || mode !== 'streets') {
            return;
        }
        // Ignore the group of a street replaced by a newer one
        let current = true;
        request<number[]>('rqrr.differenceGroup', street)
            .then((ids) => current && setGroupIds(ids))
            .catch((e: Error) => setError(e.message));
        return () => {
            current = false;
        };
    }, [selectedStreet, mode]);

    // With `add` (shift-click), the segment joins or leaves the group of the selected segment
    const selectSegment = (id: number, add = false) => {
        if (add && segmentId !== undefined) {
            setGroupIds((current) => toggledGroupIds(current, segmentId, id));
            return;
        }
        setSegmentId(id);
        setOsmStreetId(undefined);
        setNamedPrAddresses(undefined);
    };

    // With `add` (shift-click), the OSM street joins or leaves the group of the selected OSM street
    const selectOsmStreet = (id: number, add = false) => {
        if (add && osmStreetId !== undefined) {
            setGroupIds((current) => toggledGroupIds(current, osmStreetId, id));
            return;
        }
        setOsmStreetId(id);
        setSegmentId(undefined);
        setNamedPrAddresses(undefined);
    };

    // Select the OSM street and show the property registry points of a street without RQRR segment
    const locateStreet = ({ osmId, prAddresses, bounds }: StreetLocation) => {
        if (osmId === undefined) {
            setSegmentId(undefined);
            setOsmStreetId(undefined);
        } else {
            selectOsmStreet(osmId);
        }
        setNamedPrAddresses(prAddresses);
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
                    setError(`Aucune limite pour ${selected.name}`);
                }
            })
            .catch((e: Error) => setError(e.message));
    };

    React.useEffect(() => {
        const saved: Municipality[] = JSON.parse(localStorage.getItem(MUNICIPALITIES_KEY) ?? '[]');
        saved.forEach(addMunicipality);
    }, []);

    // After the restore above, which reads the saved municipalities before this first save
    React.useEffect(() => {
        localStorage.setItem(MUNICIPALITIES_KEY, JSON.stringify(municipalities));
    }, [municipalities]);

    React.useEffect(() => localStorage.setItem(MODE_KEY, mode), [mode]);

    const removeMunicipality = (code: number) => {
        setMunicipalities((current) => current.filter((m) => m.code_int !== code));
        setBoundaries((current) => {
            const others = { ...current };
            delete others[code];
            return others;
        });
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
    return (
        <WaSplitPanel
            className="app"
            primary="start"
            positionInPixels={sidePanelWidth}
            onWaReposition={onSidePanelReposition}
        >
            <aside slot="start" className="side-panel">
                <h1>Validateur d'odonymes et d'adresses</h1>
                <WaDetails summary={`Municipalités (${municipalities.length})`} open>
                    <div className="municipality-selection">
                        <MunicipalitySearch onSelect={addMunicipality} />
                        <WaButton
                            size="s"
                            variant={selectingOnMap && canSelectOnMap ? 'brand' : 'neutral'}
                            disabled={!canSelectOnMap}
                            title={
                                canSelectOnMap
                                    ? undefined
                                    : `Zoomer au niveau ${MIN_MUNICIPALITIES_ZOOM} ou plus`
                            }
                            onClick={() => setSelectingOnMap(!selectingOnMap)}
                        >
                            {selectingOnMap ? 'Terminer la sélection' : 'Sélectionner sur la carte'}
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
                                Rapport de {m.name}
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
                                    osmStreetsVersion={osmDownloaded}
                                    onIgnoredChange={incrementIgnoredVersion}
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
                                    osmStreetsVersion={osmDownloaded}
                                    onIgnoredChange={incrementIgnoredVersion}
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
                        address={matchedAddress}
                        samePoint={samePoint}
                        onSelect={selectMatchedAddress}
                        onOpenStreet={openAddressStreet}
                        sources={matchedAddressSources}
                        onDecision={(decision) => {
                            setError(undefined);
                            setMatchedAddress((address) => address && { ...address, ...decision });
                            incrementAddressesVersion();
                        }}
                        onError={setError}
                    />
                )}
                {osmDownloaded && (
                    <p>Téléchargés d’OSM : {osmDownloaded.map(replacedOsmText).join(', ')}</p>
                )}
                {error && <p className="error">{error}</p>}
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
                        boundaries={Object.values(boundaries)}
                        selectable={selectingOnMap && canSelectOnMap}
                        onMunicipalityClick={clickMunicipality}
                        onZoomChange={setZoom}
                        selectedSegmentId={segmentId}
                        onSegmentClick={selectSegment}
                        selectedOsmStreetId={osmStreetId}
                        onOsmStreetClick={selectOsmStreet}
                        groupIds={groupIds}
                        onDeselect={() => {
                            setSegmentId(undefined);
                            setOsmStreetId(undefined);
                            setNamedPrAddresses(undefined);
                            setDeselectVersion((v) => v + 1);
                        }}
                        focusBounds={streetBounds}
                        focusPoint={focusPoint}
                        splitSections={splitSections}
                        namedPrAddresses={namedPrAddresses}
                        onOsmDownloaded={(replaced) => {
                            setOsmDownloaded(replaced);
                            incrementAddressesVersion();
                        }}
                        ignoredVersion={ignoredVersion}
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
                        onAddressesLoaded={setViewAddresses}
                        onError={setError}
                    />
                </main>
                <aside slot="end" className="side-panel">
                    {mode === 'addresses' &&
                        municipalities.map((m) => (
                            <AddressValidation
                                key={m.code_int}
                                municipalityCode={m.code_int}
                                municipalityName={m.name}
                                addresses={viewAddresses}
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
                    {mode === 'streets' &&
                        municipalities.map((m) => (
                            <CombinedStreets
                                key={m.code_int}
                                municipalityCode={m.code_int}
                                municipalityName={m.name}
                                onSelect={selectStreet}
                                onSelectDifference={selectDifference}
                                onLocate={locateStreet}
                                onSectionsChange={setSplitSections}
                                ignoredVersion={ignoredVersion}
                                deselectVersion={deselectVersion}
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
