import React from 'react';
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
 * Components in display order, with their short French label and their full name in its title. Same order and colors (see `.street-component-*`
 * in styles.css) as `display_street_components` in the CLI
 */
const COMPONENTS: { key: ComponentKey; label: string; title?: string }[] = [
    { key: 'generic', label: 'Générique' },
    { key: 'determinant', label: 'Part.', title: 'Particule (déterminant)' },
    { key: 'specific', label: 'Spécifique' },
    { key: 'number', label: '#', title: 'Numéro' },
    { key: 'number_suffix', label: 'Suffixe' },
    { key: 'orientation', label: '↗', title: 'Orientation' },
    { key: 'discriminator', label: 'Discriminant' },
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
}) => (
    <div className="street-components">
        <table>
            {caption && <caption>{caption}</caption>}
            <thead>
                <tr>
                    {sources && <th>Source</th>}
                    {COMPONENTS.map(({ key, label, title }) => (
                        <th key={key} className={`street-component-${key}`} title={title}>
                            {label}
                        </th>
                    ))}
                    <th>Normalisé</th>
                    {municipalityCode !== undefined && <th>Municipalité</th>}
                    {onSelect && <th />}
                </tr>
            </thead>
            <tbody>
                {streets.map((street, index) => (
                    <tr key={`${sources?.[index]} ${street.original}`}>
                        {sources && <td>{sources[index]}</td>}
                        {COMPONENTS.map(({ key }) => (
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
                                    title="Ouvrir la rue dans la validation des rues"
                                    onClick={() => onOpen(index)}
                                >
                                    <WaIcon
                                        name="arrow-up-right-from-square"
                                        label="Ouvrir la rue dans la validation des rues"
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
                                    title="Sélectionner sur la carte"
                                    onClick={() => onSelect(index)}
                                >
                                    <WaIcon name="crosshairs" label="Sélectionner sur la carte" />
                                </WaButton>
                            </td>
                        )}
                    </tr>
                ))}
            </tbody>
        </table>
    </div>
);

export default ParsedStreetsTable;
