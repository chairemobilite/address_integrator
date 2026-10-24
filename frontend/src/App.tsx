import React, { JSX } from 'react';
import type { Geometry } from 'geojson';

import MunicipalitySearch, { type Municipality } from './components/MunicipalitySearch.js';
import MunicipalityMap from './components/MunicipalityMap.js';
import { request } from './socket.js';

const App = (): JSX.Element => {
    const [municipality, setMunicipality] = React.useState<Municipality>();
    const [boundary, setBoundary] = React.useState<Geometry>();
    const [error, setError] = React.useState<string>();

    const selectMunicipality = (selected: Municipality) => {
        setMunicipality(selected);
        setError(undefined);
        request<Geometry | null>('municipalities.boundary', selected.code_int)
            .then((geometry) => {
                setBoundary(geometry ?? undefined);
                if (!geometry) {
                    setError(`Aucune limite pour ${selected.name}`);
                }
            })
            .catch((e: Error) => setError(e.message));
    };

    return (
        <div className="app">
            <aside className="side-panel">
                <h1>Address Validator</h1>
                <MunicipalitySearch onSelect={selectMunicipality} />
                {municipality && (
                    <p>
                        <strong>{municipality.name}</strong> ({municipality.code_int})
                    </p>
                )}
                {error && <p className="error">{error}</p>}
            </aside>
            <main className="map-panel">
                <MunicipalityMap boundary={boundary} />
            </main>
        </div>
    );
};

export default App;
