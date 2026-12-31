import React from 'react';
import {
    Map,
    Source,
    Layer,
    NavigationControl,
    type MapLayerMouseEvent,
    type MapRef,
    type ViewStateChangeEvent,
} from 'react-map-gl/maplibre';
import { LngLatBounds } from 'maplibre-gl';
import type { FeatureCollection, Geometry, Position } from 'geojson';
import { useTranslation } from 'react-i18next';
import 'maplibre-gl/dist/maplibre-gl.css';

import BaseMapControl from './BaseMapControl.js';
import Districts from './Districts.js';
import EndpointGapMarkers from './EndpointGapMarkers.js';
import MovableAddressMarker, { type MovableAddress } from './MovableAddressMarker.js';
import ErrorsOnlyControl from './ErrorsOnlyControl.js';
import LanguageControl from './LanguageControl.js';
import ValidationModeControl, { type ValidationMode } from './ValidationModeControl.js';
import MapContextMenu from './MapContextMenu.js';
import MunicipalitiesInView from './MunicipalitiesInView.js';
import OsmDownloadControl, { type ReplacedOsm } from './OsmDownloadControl.js';
import OsmStreets, { OSM_CLICK_LAYER } from './OsmStreets.js';
import StreetAddresses, { AddressPoints } from './StreetAddresses.js';
import StreetChoiceMenu, { streetChoices, type StreetChoice } from './StreetChoiceMenu.js';
import RqrrRoadSegments, { RQRR_CLICK_LAYER } from './RqrrRoadSegments.js';
import { useOsmMismatches } from './useOsmMismatches.js';
import type { StreetDifference } from './combinedStreetModels.js';
import type { Municipality } from './MunicipalitySearch.js';
import { OSM_BASEMAP, getDisplayedBaseMap } from '../config/baseMapLayers.js';
import { MAPLIBRE_LOCALE } from '../config/mapLibreLocale.js';
import { ADDRESS_COLORS } from './addressColors.js';
import AddressPopup, { type ClickedAddress } from './AddressPopup.js';
import MatchedAddresses, {
    MATCHED_ADDRESSES_ID,
    OSM_ADDRESSES_ID,
    UNMATCHED_ADDRESSES_ID,
} from './MatchedAddresses.js';
import type { MatchedAddress, SourceRow } from './MatchedAddressAttributes.js';
import MatchedAddressLinks from './MatchedAddressLinks.js';
import RemovedRqaAddresses, { REMOVED_RQA_ADDRESSES_ID } from './RemovedRqaAddresses.js';
import UnmatchedAddressesControl from './UnmatchedAddressesControl.js';
import { formatUrlView, parseUrlView } from '../map/urlView.js';

/** Clickable layers of the address points (`AddressPoints` ids followed by `-points`), by source */
const ADDRESS_LAYERS: Record<string, ClickedAddress['source']> = {
    'pr-named-addresses-points': 'pr',
    'pr-street-addresses-points': 'pr',
    'rqa-street-addresses-points': 'rqa',
    [`${MATCHED_ADDRESSES_ID}-points`]: 'matched',
    [`${UNMATCHED_ADDRESSES_ID}-points`]: 'unmatched',
    [`${OSM_ADDRESSES_ID}-points`]: 'osm',
    [`${REMOVED_RQA_ADDRESSES_ID}-points`]: 'rqa_removed',
};

/** Whether the address points of the source are those of the address validation, combined or not */
const isValidationAddress = (source: ClickedAddress['source'] | undefined): boolean =>
    source === 'matched' || source === 'unmatched';

/** Zoom of a located street or address (maximum zoom of fitted bounds), where the buildings and the civic numbers
 * of the neighbouring lots are readable */
const FOCUS_ZOOM = 17;

/** Opacity of the layer dimming the map under the sections of the street being split; chosen by us, so that the
 * streets and addresses stay readable but pale */
const SPLIT_DIM_OPACITY = 0.75;
/** Zoom of the next address to validate, chosen to read its building and its door on the aerial imagery */
const NEXT_ADDRESS_ZOOM = 17.5;
/** localStorage key of the shortname of the selected basemap, selected again when the page opens */
const BASE_MAP_KEY = 'baseMap';

/** Initial view: the view of the URL path (see `parseUrlView`), else Quebec province */
const URL_VIEW = parseUrlView(window.location.pathname);
const INITIAL_VIEW = URL_VIEW ?? { longitude: -71.5, latitude: 47.5, zoom: 5 };

/**
 * Bounds of all the positions of (Multi)Polygons and (Multi)LineStrings
 * @param geometries Municipality boundaries or street lines
 */
const getBounds = (geometries: Geometry[]): LngLatBounds => {
    const bounds = new LngLatBounds();
    geometries.forEach((geometry) => {
        let positions: Position[] = [];
        if (geometry.type === 'LineString') {
            positions = geometry.coordinates;
        } else if (geometry.type === 'Polygon' || geometry.type === 'MultiLineString') {
            positions = geometry.coordinates.flat();
        } else if (geometry.type === 'MultiPolygon') {
            positions = geometry.coordinates.flat(2);
        }
        positions.forEach(([lng, lat]) => bounds.extend([lng, lat]));
    });
    return bounds;
};

/** Group of the source without selected street: the same array at each render, so nothing is highlighted again */
const NO_GROUP: number[] = [];

type Props = {
    /** Codes of the selected municipalities, whose RQRR road segments are shown */
    municipalityCodes: number[];
    boundaries: Geometry[];
    /** Clicking a municipality of the map calls `onMunicipalityClick`, with `shift` true for a shift-click */
    selectable: boolean;
    onMunicipalityClick: (municipality: Municipality, shift: boolean) => void;
    onZoomChange: (zoom: number) => void;
    /** Id of the highlighted RQRR road segment */
    selectedSegmentId?: number;
    /**
     * Clicking an RQRR road segment calls `onSegmentClick` with its id, and `add` true for a shift-click, except
     * while selecting municipalities
     */
    onSegmentClick: (id: number, add: boolean) => void;
    /** Id of the highlighted OSM street */
    selectedOsmStreetId?: number;
    /**
     * Clicking an OSM street calls `onOsmStreetClick` with its id, and `add` true for a shift-click, except while
     * selecting municipalities
     */
    onOsmStreetClick: (id: number, add: boolean) => void;
    /** Ids of the streets of the source of the selected one selected with it, highlighted too */
    groupIds: number[];
    /** Whether the selected streets are a group, to offer to change it instead of grouping them */
    isGrouped: boolean;
    /**
     * Choosing to group the selected streets with their actions, in the menu of a right-click on one of them,
     * calls `onGroup`
     */
    onGroup: () => void;
    /**
     * Choosing to remove a street of the group of the selected one (the selected one included), in the menu of
     * a right-click on it, calls `onRemoveFromGroup` with its id
     */
    onRemoveFromGroup: (id: number) => void;
    /**
     * Choosing to delete the group of the selected streets with their actions, in the menu of a right-click on
     * one of them, calls `onDeleteGroup`
     */
    onDeleteGroup: () => void;
    /** Clicking the map elsewhere than on a street calls `onDeselect`, except while selecting municipalities */
    onDeselect: () => void;
    /** Fitted when set to a new array: `[west, south, east, north]` in WGS84 */
    focusBounds?: [number, number, number, number];
    /** Centered at `NEXT_ADDRESS_ZOOM` when set to a new array: `[longitude, latitude]` in WGS84 */
    focusPoint?: [number, number];
    /** Sections of the street being split, with their `color` property */
    splitSections?: FeatureCollection;
    /** Property registry address points of a street of the property registry only, without RQRR segment */
    namedPrAddresses?: FeatureCollection;
    /** Called after a download of the OSM data, whose streets are then loaded again */
    onOsmDownloaded: (replaced: ReplacedOsm[]) => void;
    /** Incremented after a decision on the difference of a street not followed by a combination, or after
     * the combination, to compare again */
    comparedVersion: number;
    /** Validation of the street names or of the addresses, switched by a map button */
    mode: ValidationMode;
    onModeChange: (mode: ValidationMode) => void;
    /** Clicking a matched address of the address validation calls `onMatchedAddressClick`, with none elsewhere */
    onMatchedAddressClick: (address: MatchedAddress | undefined) => void;
    /** Rows of the sources of the clicked matched address, whose RQA points are linked to its property registry point */
    matchedAddressRows?: SourceRow[];
    /** Changed after a decision on an address of the address validation, to load the addresses again */
    addressesVersion: number;
    /** Open address of the address validation whose point can be moved, with its marker (see `MovableAddressMarker`) */
    movableAddress?: MovableAddress;
    /** Called after the point of the open address is moved */
    onAddressMoved: (address: MovableAddress) => void;
    /** Called when the map starts moving in the address validation (see `MatchedAddresses`) */
    onAddressesMoveStart: () => void;
    /** Called with the addresses in view after each load in the address validation (see `MatchedAddresses`) */
    onAddressesLoaded: (addresses: FeatureCollection | undefined) => void;
    /** Called with the streets to correct of the selected municipalities, undefined while they are compared */
    onStreetsToCorrectLoaded: (streets: StreetDifference[] | undefined) => void;
    /** Called with the keys of the street names differing between RQRR and OSM, by municipality code, each time
     * they are compared, undefined while those of newly selected municipalities load */
    onDifferingKeysLoaded: (keys: Record<number, string[]> | undefined) => void;
    onError: (message: string) => void;
};

/**
 * Map showing the municipalities in view, the selected municipality boundaries, their RQRR road
 * segments and OSM streets, with the basemap selection menu, the OSM streets download button and a context menu of
 * external links (right-click)
 */
const MunicipalityMap: React.FC<Props> = ({
    municipalityCodes,
    boundaries,
    selectable,
    onMunicipalityClick,
    onZoomChange,
    selectedSegmentId,
    onSegmentClick,
    selectedOsmStreetId,
    onOsmStreetClick,
    groupIds,
    isGrouped,
    onGroup,
    onRemoveFromGroup,
    onDeleteGroup,
    onDeselect,
    focusBounds,
    focusPoint,
    splitSections,
    namedPrAddresses,
    onOsmDownloaded,
    comparedVersion,
    mode,
    onModeChange,
    onMatchedAddressClick,
    matchedAddressRows,
    addressesVersion,
    movableAddress,
    onAddressMoved,
    onAddressesMoveStart,
    onAddressesLoaded,
    onStreetsToCorrectLoaded,
    onDifferingKeysLoaded,
    onError,
}) => {
    const { i18n } = useTranslation();
    const mapRef = React.useRef<MapRef>(null);
    const [baseMap, setBaseMap] = React.useState(
        () => localStorage.getItem(BASE_MAP_KEY) ?? OSM_BASEMAP.shortname
    );
    React.useEffect(() => localStorage.setItem(BASE_MAP_KEY, baseMap), [baseMap]);
    const [zoom, setZoom] = React.useState(INITIAL_VIEW.zoom);
    // Point of the last right-click, where the context menu is shown
    const [contextMenu, setContextMenu] = React.useState<{
        longitude: number;
        latitude: number;
        /** Id of the street under the right-click when it is one of several selected streets */
        groupStreetId?: number;
    }>();
    // Point of the last click on overlapping streets, where the menu to choose one of them is shown
    const [choiceMenu, setChoiceMenu] = React.useState<{
        longitude: number;
        latitude: number;
        choices: StreetChoice[];
        /** Whether the chosen street is added to the group of the selected one (shift-click) */
        add: boolean;
    }>();
    const groupStreetId = contextMenu?.groupStreetId;
    // Address point clicked, whose properties are shown in a popup
    const [clickedAddress, setClickedAddress] = React.useState<ClickedAddress>();
    // Matched address under the mouse, whose sources are shown in a popup
    const [hoveredAddress, setHoveredAddress] = React.useState<ClickedAddress>();
    // Whether the marker of the open address is pressed: no address is hovered while it is dragged. Its popup would
    // be under the pointer, and each change of the hovered address renders the map again, which puts the marker
    // back on its point: the marker dragged close to its point flickered between both.
    const [markerPressed, setMarkerPressed] = React.useState(false);
    // Whether the property registry addresses not combined yet are shown, in the address validation
    const [showUnmatched, setShowUnmatched] = React.useState(true);
    const chooseStreet = (choice: StreetChoice, add: boolean) =>
        choice.source === 'osm' ? onOsmStreetClick(choice.id, add) : onSegmentClick(choice.id, add);
    // Incremented after each OSM streets download, so the OSM streets are fetched again
    const [osmStreetsVersion, setOsmStreetsVersion] = React.useState(0);
    const [errorsOnly, setErrorsOnly] = React.useState(true);
    // Names of the selected OSM street: the RQRR segments of its street are shown with it
    const [selectedOsmNames, setSelectedOsmNames] = React.useState<string[]>([]);
    // Only one of the RQRR segment or the OSM street is selected
    const selectedStreet: { source: 'rqrr' | 'osm'; id: number } | undefined =
        selectedOsmStreetId !== undefined
            ? { source: 'osm', id: selectedOsmStreetId }
            : selectedSegmentId !== undefined
              ? { source: 'rqrr', id: selectedSegmentId }
              : undefined;
    // With "errors only", only the RQRR road segments differing from OSM are shown, under the OSM streets
    // Both versions only increase, so their sum changes with each of them
    const comparisonVersion = osmStreetsVersion + comparedVersion;
    const mismatches = useOsmMismatches(municipalityCodes, comparisonVersion, onError);
    React.useEffect(() => {
        onStreetsToCorrectLoaded(mismatches?.toCorrect);
        onDifferingKeysLoaded(mismatches?.differingKeys);
    }, [mismatches]);

    const selected: FeatureCollection = React.useMemo(
        () => ({
            type: 'FeatureCollection',
            features: boundaries.map((geometry) => ({ type: 'Feature', geometry, properties: {} })),
        }),
        [boundaries]
    );

    // The view of the URL is kept when the municipalities selected at startup are loaded, their outlines arriving
    // one after the other, until the selection changes
    const codesKey = municipalityCodes.join(',');
    const [startupCodesKey] = React.useState(codesKey);
    const keepUrlView = React.useRef(URL_VIEW !== undefined);
    React.useEffect(() => {
        if (codesKey !== startupCodesKey) {
            keepUrlView.current = false;
        }
    }, [codesKey]);
    // No fit while selecting on the map: it would zoom out of the municipalities being clicked
    React.useEffect(() => {
        if (boundaries.length > 0 && !keepUrlView.current && !selectable) {
            mapRef.current?.fitBounds(getBounds(boundaries), { padding: 40 });
        }
    }, [boundaries.length]);

    // The sections of the street being split are shown whole, over the extent of the selected street
    React.useEffect(() => {
        if (splitSections && splitSections.features.length > 0) {
            mapRef.current?.fitBounds(
                getBounds(splitSections.features.map((feature) => feature.geometry)),
                { padding: 40, animate: false }
            );
        }
    }, [splitSections]);

    React.useEffect(() => {
        if (focusBounds && !splitSections) {
            mapRef.current?.fitBounds(focusBounds, {
                padding: 40,
                maxZoom: FOCUS_ZOOM,
                animate: false,
            });
        }
    }, [focusBounds]);

    React.useEffect(() => {
        if (focusPoint) {
            mapRef.current?.jumpTo({ center: focusPoint, zoom: NEXT_ADDRESS_ZOOM });
        }
    }, [focusPoint]);

    return (
        <Map
            ref={mapRef}
            initialViewState={INITIAL_VIEW}
            // The zoom is otherwise known by the parent only once the map is zoomed
            onLoad={() => mapRef.current && onZoomChange(mapRef.current.getZoom())}
            // MapLibre reads its locale when the map is created: its controls change language on the next page load.
            // Its default texts are in English.
            locale={i18n.language === 'fr' ? MAPLIBRE_LOCALE : undefined}
            // Shift-drag zooms to a box, which swallows the shift-clicks on municipalities and on streets
            boxZoom={false}
            mapStyle={getDisplayedBaseMap(baseMap, zoom).style}
            // The OSM streets are drawn over the RQRR road segments; a click on several streets opens a menu to choose one
            interactiveLayerIds={
                selectable
                    ? []
                    : [...Object.keys(ADDRESS_LAYERS), OSM_CLICK_LAYER, RQRR_CLICK_LAYER]
            }
            onClick={(e: MapLayerMouseEvent) => {
                const features = e.features ?? [];
                // An address point is drawn over the streets: its click shows its properties only
                const address = features.find((feature) => feature.layer.id in ADDRESS_LAYERS);
                // An address of the address validation shows its sources in the left panel, emptied by a click
                // elsewhere
                const matched = address && isValidationAddress(ADDRESS_LAYERS[address.layer.id]);
                // A shift-click adds a street of the source of the selected one to its group: the streets of the
                // other source under the click, often drawn over each other, are not offered
                const add = e.originalEvent.shiftKey && selectedStreet !== undefined;
                // Emptying the address also deselects the RQRR segment, which a shift-click keeps with its group
                if (matched || !add) {
                    onMatchedAddressClick(
                        matched ? (address.properties as MatchedAddress) : undefined
                    );
                }
                if (address && !matched) {
                    setClickedAddress({
                        longitude: e.lngLat.lng,
                        latitude: e.lngLat.lat,
                        source: ADDRESS_LAYERS[address.layer.id],
                        properties: address.properties,
                    });
                }
                if (address) {
                    return;
                }
                const choices = streetChoices(features).filter(
                    (choice) => !add || choice.source === selectedStreet.source
                );
                if (choices.length === 0) {
                    if (!selectable && !add) {
                        onDeselect();
                    }
                } else if (choices.length === 1) {
                    chooseStreet(choices[0], add);
                } else {
                    setChoiceMenu({
                        longitude: e.lngLat.lng,
                        latitude: e.lngLat.lat,
                        choices,
                        add,
                    });
                }
            }}
            onZoom={(e: ViewStateChangeEvent) => {
                setZoom(e.viewState.zoom);
                onZoomChange(e.viewState.zoom);
            }}
            onMouseMove={(e: MapLayerMouseEvent) => {
                if (markerPressed) {
                    return;
                }
                // The address points of the validation and the OSM addresses under them
                const matched = e.features?.find((feature) => {
                    const source = ADDRESS_LAYERS[feature.layer.id];
                    return isValidationAddress(source) || source === 'osm';
                });
                const [longitude, latitude] =
                    matched?.geometry.type === 'Point' ? matched.geometry.coordinates : [];
                setHoveredAddress(
                    matched && {
                        longitude,
                        latitude,
                        source: ADDRESS_LAYERS[matched.layer.id],
                        properties: matched.properties,
                    }
                );
            }}
            onMouseLeave={() => setHoveredAddress(undefined)}
            onMoveEnd={(e: ViewStateChangeEvent) =>
                window.history.replaceState(null, '', formatUrlView(e.viewState))
            }
            onContextMenu={(e: MapLayerMouseEvent) => {
                e.preventDefault();
                // The changes of the group are offered on one of several selected streets
                const underClick =
                    groupIds.length > 0
                        ? streetChoices(e.features ?? []).find(
                              ({ source, id }) =>
                                  source === selectedStreet?.source &&
                                  (id === selectedStreet.id || groupIds.includes(id))
                          )
                        : undefined;
                setContextMenu({
                    longitude: e.lngLat.lng,
                    latitude: e.lngLat.lat,
                    groupStreetId: underClick?.id,
                });
            }}
        >
            {choiceMenu && (
                <StreetChoiceMenu
                    {...choiceMenu}
                    onChoose={(choice) => chooseStreet(choice, choiceMenu.add)}
                    onClose={() => setChoiceMenu(undefined)}
                />
            )}
            {clickedAddress && (
                <AddressPopup
                    address={clickedAddress}
                    onClose={() => setClickedAddress(undefined)}
                />
            )}
            {hoveredAddress && <AddressPopup address={hoveredAddress} />}
            {contextMenu && (
                <MapContextMenu
                    longitude={contextMenu.longitude}
                    latitude={contextMenu.latitude}
                    groupChanges={
                        groupStreetId === undefined
                            ? undefined
                            : isGrouped
                              ? {
                                    onRemove: () => onRemoveFromGroup(groupStreetId),
                                    onDelete: onDeleteGroup,
                                }
                              : { onGroup }
                    }
                    onClose={() => setContextMenu(undefined)}
                />
            )}
            <LanguageControl />
            <NavigationControl position="top-right" />
            <ValidationModeControl mode={mode} onChange={onModeChange} />
            <BaseMapControl current={baseMap} zoom={zoom} onChange={setBaseMap} />
            <OsmDownloadControl
                municipalityCodes={municipalityCodes}
                onDownloaded={(replaced) => {
                    setOsmStreetsVersion((version) => version + 1);
                    onOsmDownloaded(replaced);
                }}
                onError={onError}
            />
            <ErrorsOnlyControl errorsOnly={errorsOnly} onChange={setErrorsOnly} />
            <MunicipalitiesInView
                selectable={selectable}
                onClick={onMunicipalityClick}
                onError={onError}
            />
            <Source id="municipality-boundary" type="geojson" data={selected}>
                <Layer
                    id="municipality-fill"
                    type="fill"
                    paint={{ 'fill-color': '#0078d4', 'fill-opacity': 0.1 }}
                />
                <Layer
                    id="municipality-outline"
                    type="line"
                    paint={{ 'line-color': '#0078d4', 'line-width': 2 }}
                />
            </Source>
            <RqrrRoadSegments
                municipalityCodes={municipalityCodes}
                selectedId={selectedSegmentId}
                groupIds={selectedSegmentId === undefined ? NO_GROUP : groupIds}
                visibleIds={errorsOnly ? mismatches?.rqrrIds : undefined}
                shownNames={selectedOsmNames}
                combinedIds={mismatches?.combinedRqrrIds}
                highlightedDifferingIds={mismatches?.differingRqrrIds}
                onError={onError}
            />
            <OsmStreets
                municipalityCodes={municipalityCodes}
                version={osmStreetsVersion}
                selectedId={selectedOsmStreetId}
                groupIds={selectedOsmStreetId === undefined ? NO_GROUP : groupIds}
                differingIds={mismatches?.osmIds}
                combinedIds={mismatches?.combinedOsmIds}
                highlightedDifferingIds={mismatches?.differingOsmIds}
                differingOnly={errorsOnly}
                onSelectedNames={setSelectedOsmNames}
                onError={onError}
            />
            {splitSections && (
                <>
                    {/* Everything under the sections is dimmed, so that their colors stand out */}
                    <Layer
                        id="split-sections-dim"
                        type="background"
                        paint={{
                            'background-color': getDisplayedBaseMap(baseMap, zoom).dark
                                ? '#000'
                                : '#fff',
                            'background-opacity': SPLIT_DIM_OPACITY,
                        }}
                    />
                    <Source id="split-sections" type="geojson" data={splitSections}>
                        <Layer
                            id="split-sections-line"
                            type="line"
                            paint={{ 'line-color': ['get', 'color'], 'line-width': 6 }}
                        />
                    </Source>
                </>
            )}
            {/* Over the layer dimming the map while splitting a street: the districts help to choose the discriminators */}
            <Districts
                municipalityCodes={municipalityCodes}
                onTop={splitSections !== undefined}
                dark={getDisplayedBaseMap(baseMap, zoom).dark === true}
                onError={onError}
            />
            <AddressPoints
                id="pr-named-addresses"
                color={ADDRESS_COLORS.pr}
                addresses={namedPrAddresses}
            />
            <StreetAddresses
                event="propertyRegistry.streetAddresses"
                id="pr-street-addresses"
                color={ADDRESS_COLORS.pr}
                street={selectedStreet}
                onError={onError}
            />
            <StreetAddresses
                event="rqa.streetAddresses"
                id="rqa-street-addresses"
                color={ADDRESS_COLORS.rqa}
                street={selectedStreet}
                onError={onError}
            />
            {mode === 'addresses' && (
                <UnmatchedAddressesControl shown={showUnmatched} onChange={setShowUnmatched} />
            )}
            {mode === 'addresses' && (
                <RemovedRqaAddresses municipalityCodes={municipalityCodes} onError={onError} />
            )}
            {mode === 'addresses' && (
                <MatchedAddresses
                    showUnmatched={showUnmatched}
                    version={addressesVersion}
                    onMoveStart={onAddressesMoveStart}
                    onLoaded={onAddressesLoaded}
                    onError={onError}
                />
            )}
            {mode === 'addresses' && <MatchedAddressLinks rows={matchedAddressRows} />}
            {mode === 'addresses' && movableAddress && (
                <MovableAddressMarker
                    address={movableAddress}
                    onMoved={onAddressMoved}
                    onPressedChange={(pressed) => {
                        setMarkerPressed(pressed);
                        setHoveredAddress(undefined);
                    }}
                    onError={onError}
                />
            )}
            <EndpointGapMarkers
                street={selectedStreet}
                osmStreetsVersion={comparisonVersion}
                onError={onError}
            />
        </Map>
    );
};

export default MunicipalityMap;
