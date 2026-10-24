import React from 'react';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

import { request } from '../socket.js';

/** Municipality as serialized by rust/backend/src/db/quebec_municipalities/queries.rs */
export type Municipality = { id: number; code_int: number; name: string };

const DEBOUNCE_MS = 250;

type Props = { onSelect: (municipality: Municipality) => void };

/** Search box for a municipality by code or by full or partial name */
const MunicipalitySearch: React.FC<Props> = ({ onSelect }) => {
    const [query, setQuery] = React.useState('');
    const [results, setResults] = React.useState<Municipality[]>([]);
    const [error, setError] = React.useState<string>();

    React.useEffect(() => {
        if (query.trim() === '') {
            setResults([]);
            return;
        }
        // Ignore responses of queries replaced by a newer one
        let current = true;
        const timeout = setTimeout(() => {
            request<Municipality[]>('municipalities.search', query)
                .then((found) => current && (setResults(found), setError(undefined)))
                .catch((e: Error) => current && setError(e.message));
        }, DEBOUNCE_MS);
        return () => {
            current = false;
            clearTimeout(timeout);
        };
    }, [query]);

    const select = (municipality: Municipality) => {
        onSelect(municipality);
        setQuery('');
    };

    return (
        <div className="municipality-search">
            <WaInput
                label="Municipalité"
                placeholder="Code ou nom"
                withClear
                value={query}
                onInput={(e) => setQuery((e.target as HTMLInputElement).value)}
                onWaClear={() => setQuery('')}
            />
            {error && <p className="error">{error}</p>}
            <ul className="municipality-search-results">
                {results.map((municipality) => (
                    <li key={municipality.id}>
                        <button type="button" onClick={() => select(municipality)}>
                            {municipality.name} <small>({municipality.code_int})</small>
                        </button>
                    </li>
                ))}
            </ul>
        </div>
    );
};

export default MunicipalitySearch;
