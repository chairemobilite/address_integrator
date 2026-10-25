import React, { JSX } from 'react';
import type { Geometry } from 'geojson';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import WaTag from '@awesome.me/webawesome/dist/react/tag/index.js';

import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import { MIN_MUNICIPALITIES_ZOOM } from './components/MunicipalitiesInView.js';
import { request } from './socket.js';

const App = (): JSX.Element => {
    const [municipalities, setMunicipalities] = React.useState<Municipality[]>([]);
    // Boundaries of the selected municipalities, by municipality code
    const [boundaries, setBoundaries] = React.useState<Record<number, Geometry>>({});
    const [error, setError] = React.useState<string>();
    const [zoom, setZoom] = React.useState(0);
    const [selectingOnMap, setSelectingOnMap] = React.useState(false);
    const canSelectOnMap = zoom >= MIN_MUNICIPALITIES_ZOOM;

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
        <div className="app">
            <aside className="side-panel">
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
                </WaDetails>
                {error && <p className="error">{error}</p>}
            </aside>
            <main className="map-panel">
                <MunicipalityMap
                    municipalityCodes={municipalities.map((m) => m.code_int)}
                    boundaries={Object.values(boundaries)}
                    selectable={selectingOnMap && canSelectOnMap}
                    onMunicipalityClick={clickMunicipality}
                    onZoomChange={setZoom}
                    onError={setError}
                />
            </main>
        </div>
    );
};

export default App;
