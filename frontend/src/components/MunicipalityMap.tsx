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
import 'maplibre-gl/dist/maplibre-gl.css';

import BaseMapControl from './BaseMapControl.js';
import EndpointGapMarkers from './EndpointGapMarkers.js';
import ErrorsOnlyControl from './ErrorsOnlyControl.js';
import MapContextMenu from './MapContextMenu.js';
import MunicipalitiesInView from './MunicipalitiesInView.js';
import OsmStreetsDownloadControl, { type ReplacedStreets } from './OsmStreetsDownloadControl.js';
import OsmStreets, { OSM_CLICK_LAYER } from './OsmStreets.js';
import StreetAddresses, { AddressPoints } from './StreetAddresses.js';
import StreetChoiceMenu, { streetChoices, type StreetChoice } from './StreetChoiceMenu.js';
import RqrrRoadSegments, { RQRR_CLICK_LAYER } from './RqrrRoadSegments.js';
import { useOsmMismatches } from './useOsmMismatches.js';
import type { Municipality } from './MunicipalitySearch.js';
import { getDisplayedBaseMap } from '../config/baseMapLayers.js';
import { MAPLIBRE_LOCALE } from '../config/mapLibreLocale.js';
import { ADDRESS_COLORS } from './addressColors.js';

/** Initial view: Quebec province */
const INITIAL_VIEW = { longitude: -71.5, latitude: 47.5, zoom: 5 };

/**
 * Bounds of all the positions of (Multi)Polygons
 * @param geometries Municipality boundaries
 */
const getBounds = (geometries: Geometry[]): LngLatBounds => {
    const bounds = new LngLatBounds();
    geometries.forEach((geometry) => {
        let positions: Position[] = [];
        if (geometry.type === 'Polygon') {
            positions = geometry.coordinates.flat();
        } else if (geometry.type === 'MultiPolygon') {
            positions = geometry.coordinates.flat(2);
        }
        positions.forEach(([lng, lat]) => bounds.extend([lng, lat]));
    });
    return bounds;
};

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
    /** Clicking an RQRR road segment calls `onSegmentClick` with its id, except while selecting municipalities */
    onSegmentClick: (id: number) => void;
    /** Id of the highlighted OSM street */
    selectedOsmStreetId?: number;
    /** Clicking an OSM street calls `onOsmStreetClick` with its id, except while selecting municipalities */
    onOsmStreetClick: (id: number) => void;
    /** Clicking the map elsewhere than on a street calls `onDeselect`, except while selecting municipalities */
    onDeselect: () => void;
    /** Fitted when set to a new array: `[west, south, east, north]` in WGS84 */
    focusBounds?: [number, number, number, number];
    /** Sections of the street being split, with their `color` property */
    splitSections?: FeatureCollection;
    /** Property registry address points of a street of the property registry only, without RQRR segment */
    namedPrAddresses?: FeatureCollection;
    onOsmStreetsDownloaded: (replaced: ReplacedStreets[]) => void;
    /** Changed after the difference of a street is ignored or no longer ignored, to compare again */
    ignoredVersion: number;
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
    onDeselect,
    focusBounds,
    splitSections,
    namedPrAddresses,
    onOsmStreetsDownloaded,
    ignoredVersion,
    onError,
}) => {
    const mapRef = React.useRef<MapRef>(null);
    const [baseMap, setBaseMap] = React.useState('osm');
    const [zoom, setZoom] = React.useState(INITIAL_VIEW.zoom);
    // Point of the last right-click, where the context menu is shown
    const [contextMenu, setContextMenu] = React.useState<{ longitude: number; latitude: number }>();
    // Point of the last click on overlapping streets, where the menu to choose one of them is shown
    const [choiceMenu, setChoiceMenu] = React.useState<{
        longitude: number;
        latitude: number;
        choices: StreetChoice[];
    }>();
    const chooseStreet = (choice: StreetChoice) =>
        choice.source === 'osm' ? onOsmStreetClick(choice.id) : onSegmentClick(choice.id);
    // Incremented after each OSM streets download, so the OSM streets are fetched again
    const [osmStreetsVersion, setOsmStreetsVersion] = React.useState(0);
    const [errorsOnly, setErrorsOnly] = React.useState(true);
    // Only one of the RQRR segment or the OSM street is selected
    const selectedStreet: { source: 'rqrr' | 'osm'; id: number } | undefined =
        selectedOsmStreetId !== undefined
            ? { source: 'osm', id: selectedOsmStreetId }
            : selectedSegmentId !== undefined
              ? { source: 'rqrr', id: selectedSegmentId }
              : undefined;
    // With "errors only", only the RQRR road segments differing from OSM are shown, under the OSM streets
    // Both versions only increase, so their sum changes with each of them
    const comparisonVersion = osmStreetsVersion + ignoredVersion;
    const mismatches = useOsmMismatches(municipalityCodes, comparisonVersion, onError);

    const selected: FeatureCollection = React.useMemo(
        () => ({
            type: 'FeatureCollection',
            features: boundaries.map((geometry) => ({ type: 'Feature', geometry, properties: {} })),
        }),
        [boundaries]
    );

    // No fit while selecting on the map: it would zoom out of the municipalities being clicked
    React.useEffect(() => {
        if (boundaries.length > 0 && !selectable) {
            mapRef.current?.fitBounds(getBounds(boundaries), { padding: 40 });
        }
    }, [boundaries.length]);

    React.useEffect(() => {
        if (focusBounds) {
            mapRef.current?.fitBounds(focusBounds, { padding: 40, maxZoom: 17, animate: false });
        }
    }, [focusBounds]);

    return (
        <Map
            ref={mapRef}
            initialViewState={INITIAL_VIEW}
            locale={MAPLIBRE_LOCALE}
            // Shift-drag zooms to a box, which swallows the shift-clicks on municipalities
            boxZoom={!selectable}
            mapStyle={getDisplayedBaseMap(baseMap, zoom).style}
            // The OSM streets are drawn over the RQRR road segments; a click on several streets opens a menu to choose one
            interactiveLayerIds={selectable ? [] : [OSM_CLICK_LAYER, RQRR_CLICK_LAYER]}
            onClick={(e: MapLayerMouseEvent) => {
                const choices = streetChoices(e.features ?? []);
                if (choices.length === 0) {
                    if (!selectable) {
                        onDeselect();
                    }
                } else if (choices.length === 1) {
                    chooseStreet(choices[0]);
                } else {
                    setChoiceMenu({ longitude: e.lngLat.lng, latitude: e.lngLat.lat, choices });
                }
            }}
            onZoom={(e: ViewStateChangeEvent) => {
                setZoom(e.viewState.zoom);
                onZoomChange(e.viewState.zoom);
            }}
            onContextMenu={(e: MapLayerMouseEvent) => {
                e.preventDefault();
                setContextMenu({ longitude: e.lngLat.lng, latitude: e.lngLat.lat });
            }}
        >
            {choiceMenu && (
                <StreetChoiceMenu
                    {...choiceMenu}
                    onChoose={chooseStreet}
                    onClose={() => setChoiceMenu(undefined)}
                />
            )}
            {contextMenu && (
                <MapContextMenu {...contextMenu} onClose={() => setContextMenu(undefined)} />
            )}
            <NavigationControl position="top-right" />
            <BaseMapControl current={baseMap} zoom={zoom} onChange={setBaseMap} />
            <OsmStreetsDownloadControl
                municipalityCodes={municipalityCodes}
                onDownloaded={(replaced) => {
                    setOsmStreetsVersion((version) => version + 1);
                    onOsmStreetsDownloaded(replaced);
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
                visibleIds={errorsOnly ? mismatches?.rqrrIds : undefined}
                onError={onError}
            />
            <OsmStreets
                municipalityCodes={municipalityCodes}
                version={osmStreetsVersion}
                selectedId={selectedOsmStreetId}
                differingIds={mismatches?.osmIds}
                differingOnly={errorsOnly}
                onError={onError}
            />
            {splitSections && (
                <Source id="split-sections" type="geojson" data={splitSections}>
                    <Layer
                        id="split-sections-line"
                        type="line"
                        paint={{ 'line-color': ['get', 'color'], 'line-width': 6 }}
                    />
                </Source>
            )}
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
            <EndpointGapMarkers
                street={selectedStreet}
                osmStreetsVersion={comparisonVersion}
                onError={onError}
            />
        </Map>
    );
};

export default MunicipalityMap;
