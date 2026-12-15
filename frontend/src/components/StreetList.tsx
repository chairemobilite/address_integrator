import React, { JSX } from 'react';
import { Trans, useTranslation } from 'react-i18next';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import WaSpinner from '@awesome.me/webawesome/dist/react/spinner/index.js';

import { ADDRESS_COLORS } from './addressColors.js';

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
    /** Whether the name has parentheses that are not a known discriminator: not to confirm as it is */
    hasInvalidParentheses?: boolean;
};

/** Toponymie Québec search of a name, the odonyms having no record number in Odonymie Québec */
const toponymieUrl = (name: string) =>
    `https://toponymie.gouv.qc.ca/ct/ToposWeb/recherche.aspx?s=${encodeURIComponent(name)}`;

/** Number of addresses of a street key in each source (`combinedStreets.addressCountsByKey`) */
export type KeyAddressCounts = {
    rqa: number;
    /** Property registry units with and without civic number */
    pr_civic: number;
    pr_no_civic: number;
    dgeq: number;
    /** Whether `dgeq` counts all the sections of the street, DGEQ having no discriminator */
    dgeq_all_sections: boolean;
};

/** Count in bold with the color of its source when the street has addresses there */
const Count = ({ count, color }: { count: number; color: string }) =>
    count > 0 ? <strong style={{ color }}>{count}</strong> : <>{count}</>;

// OSM has no address count until the entrances are imported with their street
const addressCountsLabel = (counts: KeyAddressCounts) => (
    <Trans
        i18nKey={
            counts.dgeq_all_sections
                ? 'streetList.addressCountsAllSections'
                : 'streetList.addressCounts'
        }
        components={{
            rqa: <Count count={counts.rqa} color={ADDRESS_COLORS.rqa} />,
            prCivic: <Count count={counts.pr_civic} color={ADDRESS_COLORS.pr} />,
            prNoCivic: <Count count={counts.pr_no_civic} color={ADDRESS_COLORS.pr} />,
            prTotal: <strong>{counts.pr_civic + counts.pr_no_civic}</strong>,
            dgeq: <Count count={counts.dgeq} color={ADDRESS_COLORS.dgeq} />,
        }}
    />
);

const byName = (a: ListedStreet, b: ListedStreet) => a.name.localeCompare(b.name, 'fr');

/** Button of a street: shown for the streets accepted by `when`, and called with the street */
export type StreetAction = {
    label: string;
    onClick: (street: ListedStreet) => void | Promise<unknown>;
    when?: (street: ListedStreet) => boolean;
};

type StreetListProps = {
    title: string;
    streets: ListedStreet[];
    /** Called with the RQRR odonym of the clicked street; streets without one are disabled */
    onSelect: (street: ListedStreet) => void;
    /**
     * Buttons shown after each street (only the streets accepted by `when`), called with the street; a
     * spinner is shown until the returned promise settles
     */
    actions?: StreetAction[];
    /** Called with the street of the clicked warning icon */
    onManualClick?: (street: ListedStreet) => void;
    /** Address counts by street key, shown below the streets having them */
    addressCounts?: Record<string, KeyAddressCounts>;
    /** Called with each clicked street, even when it cannot be selected, e.g. to load its counts */
    onShow?: (street: ListedStreet) => void;
    /** Called with the streets of the list by the button counting their addresses, shown when given */
    onCountAll?: (streets: ListedStreet[]) => Promise<void>;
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
 * @param props.addressCounts Address counts by street key, shown below the streets having them
 * @param props.onShow Called with each clicked street, even when it cannot be selected
 * @param props.onCountAll Called with the streets of the list by the button counting their addresses
 * @param props.isSelectable Whether the street can be selected, by default when in RQRR
 */
const StreetList = ({
    title,
    streets,
    onSelect,
    actions = [],
    onManualClick,
    addressCounts,
    onShow,
    onCountAll,
    isSelectable = (street) => !!street.rqrrName,
}: StreetListProps): JSX.Element => {
    const { t } = useTranslation();
    // While the addresses of the whole list are counted, on demand only (slow for a large city)
    const [counting, setCounting] = React.useState(false);
    const countAll = () => {
        setCounting(true);
        onCountAll?.(streets).finally(() => setCounting(false));
    };
    // Street key and label of the action waiting for the server
    const [pending, setPending] = React.useState<string>();
    const runAction = (action: (typeof actions)[number], street: ListedStreet) => {
        const result = action.onClick(street);
        if (result instanceof Promise) {
            const id = `${street.key}\n${action.label}`;
            setPending(id);
            result.finally(() => setPending((current) => (current === id ? undefined : current)));
        }
    };
    return (
        <WaDetails summary={`${title} (${streets.length})`}>
            {onCountAll && streets.length > 0 && (
                <button
                    type="button"
                    className="street-action"
                    disabled={counting}
                    onClick={countAll}
                >
                    {counting ? t('streetList.counting') : t('streetList.countAddresses')}
                </button>
            )}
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
                                    title={t('streetList.manual')}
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
                                    disabled={pending === `${street.key}\n${action.label}`}
                                    onClick={() => runAction(action, street)}
                                >
                                    {action.label}
                                    {pending === `${street.key}\n${action.label}` && <WaSpinner />}
                                </button>
                            ))}
                        {addressCounts?.[street.key] && (
                            <small className="street-note">
                                {addressCountsLabel(addressCounts[street.key])}
                            </small>
                        )}
                        {street.note && <small className="street-note">{street.note}</small>}
                    </li>
                ))}
            </ul>
        </WaDetails>
    );
};

export default StreetList;
