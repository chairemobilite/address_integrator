import React, { JSX } from 'react';
import type { Geometry } from 'geojson';
import WaTag from '@awesome.me/webawesome/dist/react/tag/index.js';

import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import { request } from './socket.js';

const App = (): JSX.Element => {
    const [municipalities, setMunicipalities] = React.useState<Municipality[]>([]);
    // Boundaries of the selected municipalities, by municipality code
    const [boundaries, setBoundaries] = React.useState<Record<number, Geometry>>({});
    const [error, setError] = React.useState<string>();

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

    return (
        <div className="app">
            <aside className="side-panel">
                <h1>Address Validator</h1>
                <MunicipalitySearch onSelect={addMunicipality} />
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
                {error && <p className="error">{error}</p>}
            </aside>
            <main className="map-panel">
                <MunicipalityMap boundaries={Object.values(boundaries)} />
            </main>
        </div>
    );
};

export default App;
