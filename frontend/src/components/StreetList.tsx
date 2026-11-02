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
    /** Shows a warning icon: modified or confirmed by the user */
    manual?: boolean;
    /** Shown below the street, e.g. why it is to check */
    note?: string;
};

/** Toponymie Québec search of a name, the odonyms having no record number in Odonymie Québec */
const toponymieUrl = (name: string) =>
    `https://toponymie.gouv.qc.ca/ct/ToposWeb/recherche.aspx?s=${encodeURIComponent(name)}`;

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
    /** Called with the street of the clicked warning icon */
    onManualClick?: (street: ListedStreet) => void;
    /** Called with each clicked street, even when it cannot be selected, e.g. to show it */
    onShow?: (street: ListedStreet) => void;
    /** Whether the street can be selected, by default when in RQRR */
    isSelectable?: (street: ListedStreet) => boolean;
};

/**
 * Collapsible list of streets with their sources, sorted by name
 * @param props.title Title, followed by the number of streets
 * @param props.streets Streets of the list
 * @param props.onSelect Called with the clicked street; the name of a street in Odonymie Québec links
 *   to its Toponymie Québec search
 * @param props.actions Buttons shown after each street, called with the street
 * @param props.onManualClick Called with the street of the clicked warning icon
 * @param props.onShow Called with each clicked street, even when it cannot be selected
 * @param props.isSelectable Whether the street can be selected, by default when in RQRR
 */
const StreetList = ({
    title,
    streets,
    onSelect,
    actions = [],
    onManualClick,
    onShow,
    isSelectable = (street) => !!street.rqrrName,
}: StreetListProps): JSX.Element => {
    return (
        <WaDetails summary={`${title} (${streets.length})`}>
            <ul className="search-results">
                {[...streets].sort(byName).map((street) => (
                    <li key={street.key}>
                        <button
                            type="button"
                            aria-disabled={!isSelectable(street)}
                            onClick={() => {
                                onShow?.(street);
                                if (isSelectable(street)) {
                                    onSelect(street);
                                }
                            }}
                        >
                            <span className="combined-street-confirmed">
                                {street.confirmed ? '✓' : ''}
                            </span>
                            {street.manual && (
                                <span
                                    className="street-manual"
                                    title="Modifiée ou confirmée manuellement"
                                    onClick={(event) => {
                                        event.stopPropagation();
                                        onManualClick?.(street);
                                    }}
                                >
                                    ⚠
                                </span>
                            )}
                            {street.sources.includes('QO') ? (
                                <a
                                    href={toponymieUrl(street.name)}
                                    target="_blank"
                                    rel="noreferrer"
                                    onClick={(event) => event.stopPropagation()}
                                >
                                    {street.name}
                                </a>
                            ) : (
                                street.name
                            )}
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
};

export default StreetList;
