import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

/** Street name components, as serialized from `ParsedStreet` (rust/shared/src/types/parsed_street.rs) */
export type ParsedStreet = {
    original: string;
    /** Lowercase name without accents, abbreviations expanded: the key matching the sources */
    normalized: string;
    generic: string | null;
    determinant: string | null;
    specific: string | null;
    number: number | null;
    number_suffix: string | null;
    orientation: string | null;
    discriminator: string | null;
};

type ComponentKey = Exclude<keyof ParsedStreet, 'original' | 'normalized'>;

/**
 * Components in display order: their short label and their full name in its title are the `parsedStreetsTable.labels`
 * and `parsedStreetsTable.titles` translations. Same order and colors (see `.street-component-*` in styles.css) as
 * `display_street_components` in the CLI
 */
const COMPONENTS: ComponentKey[] = [
    'generic',
    'determinant',
    'specific',
    'number',
    'number_suffix',
    'orientation',
    'discriminator',
];

type Props = {
    streets: ParsedStreet[];
    caption?: string;
    /** Source of each street (e.g. RQRR, OSM), shown in a first column when set */
    sources?: string[];
    /** Shown in a last column when set */
    municipalityCode?: number;
    /** When set, a button at the end of each row calls it with the index of the street */
    onSelect?: (index: number) => void;
    /** When set, a button after the normalized name of each row calls it with the index of the street, to open it
     * in the street validation */
    onOpen?: (index: number) => void;
};

/**
 * Table of street names with one colored column per component, empty when the name lacks it, and the
 * normalized name
 */
const ParsedStreetsTable: React.FC<Props> = ({
    streets,
    caption,
    sources,
    municipalityCode,
    onSelect,
    onOpen,
}) => {
    const { t } = useTranslation();
    return (
        <div className="street-components">
            <table>
                {caption && <caption>{caption}</caption>}
                <thead>
                    <tr>
                        {sources && <th>{t('parsedStreetsTable.source')}</th>}
                        {COMPONENTS.map((key) => (
                            <th
                                key={key}
                                className={`street-component-${key}`}
                                title={t(`parsedStreetsTable.titles.${key}`)}
                            >
                                {t(`parsedStreetsTable.labels.${key}`)}
                            </th>
                        ))}
                        <th>{t('parsedStreetsTable.normalized')}</th>
                        {municipalityCode !== undefined && (
                            <th>{t('parsedStreetsTable.municipality')}</th>
                        )}
                        {onSelect && <th />}
                    </tr>
                </thead>
                <tbody>
                    {streets.map((street, index) => (
                        <tr key={`${sources?.[index]} ${street.original}`}>
                            {sources && <td>{sources[index]}</td>}
                            {COMPONENTS.map((key) => (
                                <td key={key} className={`street-component-${key}`}>
                                    {street[key]}
                                </td>
                            ))}
                            <td>
                                {street.normalized}
                                {onOpen && (
                                    <WaButton
                                        size="s"
                                        appearance="plain"
                                        title={t('parsedStreetsTable.open')}
                                        onClick={() => onOpen(index)}
                                    >
                                        <WaIcon
                                            name="arrow-up-right-from-square"
                                            label={t('parsedStreetsTable.open')}
                                        />
                                    </WaButton>
                                )}
                            </td>
                            {municipalityCode !== undefined && <td>{municipalityCode}</td>}
                            {onSelect && (
                                <td>
                                    <WaButton
                                        size="s"
                                        appearance="plain"
                                        title={t('parsedStreetsTable.select')}
                                        onClick={() => onSelect(index)}
                                    >
                                        <WaIcon
                                            name="crosshairs"
                                            label={t('parsedStreetsTable.select')}
                                        />
                                    </WaButton>
                                </td>
                            )}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
};

export default ParsedStreetsTable;
