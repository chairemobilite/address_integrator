import React from 'react';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

const DEBOUNCE_MS = 250;

type Props<T> = {
    label: string;
    placeholder: string;
    /** Results of a non-empty query */
    search: (query: string) => Promise<T[]>;
    resultKey: (result: T) => React.Key;
    renderResult: (result: T) => React.ReactNode;
    /** Called with the clicked result, the query is then cleared. Without it, the results are not clickable
     * themselves: `renderResult` has their buttons */
    onSelect?: (result: T) => void;
    /** Text shown when nothing is found */
    noResult?: string;
};

/** Debounced search box with a list of results, clickable with `onSelect` */
const SearchBox = <T,>({
    label,
    placeholder,
    search,
    resultKey,
    renderResult,
    onSelect,
    noResult,
}: Props<T>): React.JSX.Element => {
    const [query, setQuery] = React.useState('');
    // Undefined without a query or before the first answer
    const [results, setResults] = React.useState<T[]>();
    const [error, setError] = React.useState<string>();

    React.useEffect(() => {
        if (query.trim() === '') {
            setResults(undefined);
            return;
        }
        // Ignore responses of queries replaced by a newer one
        let current = true;
        const timeout = setTimeout(() => {
            search(query)
                .then((found) => current && (setResults(found), setError(undefined)))
                .catch((e: Error) => current && setError(e.message));
        }, DEBOUNCE_MS);
        return () => {
            current = false;
            clearTimeout(timeout);
        };
    }, [query, search]);

    const select = (result: T) => {
        onSelect?.(result);
        setQuery('');
    };

    return (
        <div className="search-box">
            <WaInput
                label={label}
                placeholder={placeholder}
                withClear
                value={query}
                onInput={(e) => setQuery((e.target as HTMLInputElement).value)}
                onWaClear={() => setQuery('')}
            />
            {error && <p className="error">{error}</p>}
            {noResult && !error && results?.length === 0 && <p>{noResult}</p>}
            <ul className="search-results">
                {results?.map((result) => (
                    <li key={resultKey(result)}>
                        {onSelect ? (
                            <button type="button" onClick={() => select(result)}>
                                {renderResult(result)}
                            </button>
                        ) : (
                            renderResult(result)
                        )}
                    </li>
                ))}
            </ul>
        </div>
    );
};

export default SearchBox;
