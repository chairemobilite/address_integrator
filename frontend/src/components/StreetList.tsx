import React, { JSX } from 'react';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';

/** Street of a `StreetList` */
export type ListedStreet = {
    /** Unique key in the list, e.g. the normalized name */
    key: string;
    name: string;
    /** RQRR odonym, to show the street on the map, null when not in RQRR */
    rqrrName: string | null;
    /** Abbreviations of the sources containing the street */
    sources: string[];
    /** Shows a green check mark */
    confirmed?: boolean;
};

type StreetListProps = {
    title: string;
    streets: ListedStreet[];
    /** Called with the RQRR odonym of the clicked street; streets without one are disabled */
    onSelect: (rqrrName: string) => void;
    /** Button shown after each street, called with the street key */
    action?: { label: string; onClick: (key: string) => void };
};

/**
 * Collapsible list of streets with their sources
 * @param props.title Title, followed by the number of streets
 * @param props.streets Streets of the list
 * @param props.onSelect Called with the RQRR odonym of the clicked street
 * @param props.action Button shown after each street, called with the street key
 */
const StreetList = ({ title, streets, onSelect, action }: StreetListProps): JSX.Element => (
    <WaDetails summary={`${title} (${streets.length})`}>
        <ul className="search-results">
            {streets.map((street) => (
                <li key={street.key}>
                    <button
                        type="button"
                        disabled={!street.rqrrName}
                        onClick={() => street.rqrrName && onSelect(street.rqrrName)}
                    >
                        <span className="combined-street-confirmed">
                            {street.confirmed ? '✓' : ''}
                        </span>
                        {street.name}
                        <small>{street.sources.join(' ')}</small>
                    </button>
                    {action && (
                        <button
                            type="button"
                            className="street-action"
                            onClick={() => action.onClick(street.key)}
                        >
                            {action.label}
                        </button>
                    )}
                </li>
            ))}
        </ul>
    </WaDetails>
);

export default StreetList;
