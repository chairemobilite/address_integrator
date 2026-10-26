import React, { JSX } from 'react';
import type { Geometry } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import WaSplitPanel from '@awesome.me/webawesome/dist/react/split-panel/index.js';
import type SplitPanel from '@awesome.me/webawesome/dist/components/split-panel/split-panel.js';
import WaTag from '@awesome.me/webawesome/dist/react/tag/index.js';

import BilingualTerritories from './components/BilingualTerritories.js';
import EndpointGaps, { type EndpointGap } from './components/EndpointGaps.js';
import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import { MIN_MUNICIPALITIES_ZOOM } from './components/MunicipalitiesInView.js';
import OsmMismatchReasons from './components/OsmMismatchReasons.js';
import OsmStreetAttributes from './components/OsmStreetAttributes.js';
import RoadSegmentAttributes from './components/RoadSegmentAttributes.js';
import type { ReplacedStreets } from './components/OsmStreetsDownloadControl.js';
import StreetSearch, { type StreetNameLocation } from './components/StreetSearch.js';
import { request } from './socket.js';

/** localStorage key of the side panel width in pixels */
const SIDE_PANEL_WIDTH_KEY = 'sidePanelWidth';
const DEFAULT_SIDE_PANEL_WIDTH = 352;

const App = (): JSX.Element => {
    // Controlled, otherwise the split panel goes back to its initial width at each render
    const [sidePanelWidth, setSidePanelWidth] = React.useState(
        () => Number(localStorage.getItem(SIDE_PANEL_WIDTH_KEY)) || DEFAULT_SIDE_PANEL_WIDTH
    );
    const [municipalities, setMunicipalities] = React.useState<Municipality[]>([]);
    // Boundaries of the selected municipalities, by municipality code
    const [boundaries, setBoundaries] = React.useState<Record<number, Geometry>>({});
    const [error, setError] = React.useState<string>();
    // Result of the last OSM streets download
    const [osmStreetsDownloaded, setOsmStreetsDownloaded] = React.useState<ReplacedStreets[]>();
    const [zoom, setZoom] = React.useState(0);
    const [selectingOnMap, setSelectingOnMap] = React.useState(false);
    // Id of the RQRR road segment clicked on the map or found by the street search
    const [segmentId, setSegmentId] = React.useState<number>();
    // Id of the OSM street clicked on the map, only one of the RQRR segment or the OSM street is selected
    const [osmStreetId, setOsmStreetId] = React.useState<number>();
    // Extent of the street found by the street search, fitted by the map
    const [streetBounds, setStreetBounds] = React.useState<StreetNameLocation['bounds']>();
    // Street end gap between RQRR and OSM clicked in the list, shown on the map
    const [endpointGap, setEndpointGap] = React.useState<EndpointGap>();
    const canSelectOnMap = zoom >= MIN_MUNICIPALITIES_ZOOM;

    const selectSegment = (id: number) => {
        setSegmentId(id);
        setOsmStreetId(undefined);
    };

    const selectOsmStreet = (id: number) => {
        setOsmStreetId(id);
        setSegmentId(undefined);
    };

    // Select a segment of the street and fit the map to all its segments
    const selectStreet = (street: StreetNameLocation) => {
        selectSegment(street.segment_id);
        setStreetBounds(street.bounds);
    };

    // Show the gap and fit the map to both street ends
    const selectEndpointGap = (gap: EndpointGap) => {
        setEndpointGap(gap);
        const [lons, lats] = [0, 1].map((i) => [gap.end[i], gap.other_point[i]]);
        setStreetBounds([
            Math.min(...lons),
            Math.min(...lats),
            Math.max(...lons),
            Math.max(...lats),
        ]);
    };

    const addMunicipality = (selected: Municipality) => {
        if (municipalities.some((m) => m.code_int === selected.code_int)) {
            return;
        }
        setMunicipalities((current) => [...current, selected]);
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

    return (
        <WaSplitPanel
            className="app"
            primary="start"
            positionInPixels={sidePanelWidth}
            onWaReposition={(e) => {
                // Also receives the bubbling wa-reposition events of the popups inside the panels
                if (e.target !== e.currentTarget) {
                    return;
                }
                const width = Math.round((e.target as SplitPanel).positionInPixels);
                setSidePanelWidth(width);
                localStorage.setItem(SIDE_PANEL_WIDTH_KEY, String(width));
            }}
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
                    <BilingualTerritories
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        onError={setError}
                    />
                </WaDetails>
                {municipalities.length > 0 && (
                    <StreetSearch
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        onSelect={selectStreet}
                    />
                )}
                {municipalities.length > 0 && (
                    <EndpointGaps
                        municipalityCodes={municipalities.map((m) => m.code_int)}
                        osmStreetsVersion={osmStreetsDownloaded}
                        onSelect={selectEndpointGap}
                        onError={setError}
                    />
                )}
                {osmStreetId !== undefined && (
                    <>
                        <OsmMismatchReasons
                            source="osm"
                            id={osmStreetId}
                            osmStreetsVersion={osmStreetsDownloaded}
                            onError={setError}
                        />
                        <OsmStreetAttributes streetId={osmStreetId} onError={setError} />
                    </>
                )}
                {segmentId !== undefined && (
                    <OsmMismatchReasons
                        source="rqrr"
                        id={segmentId}
                        osmStreetsVersion={osmStreetsDownloaded}
                        onError={setError}
                    />
                )}
                {segmentId !== undefined && (
                    <RoadSegmentAttributes
                        segmentId={segmentId}
                        onStreetSelect={selectStreet}
                        onError={setError}
                    />
                )}
                {osmStreetsDownloaded && (
                    <p>
                        Rues OSM téléchargées :{' '}
                        {osmStreetsDownloaded
                            .map(
                                ({ municipalityCode, streets }) =>
                                    `${streets} (${municipalityCode})`
                            )
                            .join(', ')}
                    </p>
                )}
                {error && <p className="error">{error}</p>}
            </aside>
            <main slot="end" className="map-panel">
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
                    focusBounds={streetBounds}
                    endpointGap={endpointGap}
                    onOsmStreetsDownloaded={setOsmStreetsDownloaded}
                    onError={setError}
                />
            </main>
        </WaSplitPanel>
    );
};

export default App;
