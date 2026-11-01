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
    /** Normalized name of the split street, for a section with a discriminator added by hand */
    splitFrom?: string | null;
    /** Shown below the street, e.g. why it is to check */
    note?: string;
};

const byName = (a: ListedStreet, b: ListedStreet) => a.name.localeCompare(b.name, 'fr');

type StreetListProps = {
    title: string;
    streets: ListedStreet[];
    /** Called with the RQRR odonym of the clicked street; streets without one are disabled */
    onSelect: (street: ListedStreet) => void;
    /** Buttons shown after each street (only the streets accepted by `when`), called with the street */
    actions?: {
        label: string;
        onClick: (street: ListedStreet) => void;
        when?: (street: ListedStreet) => boolean;
    }[];
};

/**
 * Collapsible list of streets with their sources, sorted by name
 * @param props.title Title, followed by the number of streets
 * @param props.streets Streets of the list
 * @param props.onSelect Called with the clicked street
 * @param props.actions Buttons shown after each street, called with the street
 */
const StreetList = ({ title, streets, onSelect, actions = [] }: StreetListProps): JSX.Element => (
    <WaDetails summary={`${title} (${streets.length})`}>
        <ul className="search-results">
            {[...streets].sort(byName).map((street) => (
                <li key={street.key}>
                    <button
                        type="button"
                        disabled={!street.rqrrName}
                        onClick={() => onSelect(street)}
                    >
                        <span className="combined-street-confirmed">
                            {street.confirmed ? '✓' : ''}
                        </span>
                        {street.name}
                        <small>{street.sources.join(' ')}</small>
                    </button>
                    {actions
                        .filter((action) => action.when?.(street) ?? true)
                        .map((action) => (
                            <button
                                key={action.label}
                                type="button"
                                className="street-action"
                                onClick={() => action.onClick(street)}
                            >
                                {action.label}
                            </button>
                        ))}
                    {street.note && <small className="street-note">{street.note}</small>}
                </li>
            ))}
        </ul>
    </WaDetails>
);

export default StreetList;
