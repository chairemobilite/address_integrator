import React from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

/** Street name components, as serialized from `ParsedStreet` (rust/shared/src/types/parsed_street.rs) */
export type ParsedStreet = {
    original: string;
    generic: string | null;
    determinant: string | null;
    specific: string | null;
    number: number | null;
    number_suffix: string | null;
    orientation: string | null;
    discriminator: string | null;
};

/**
 * Components in display order, with their French label. Same order and colors (see `.street-component-*`
 * in styles.css) as `display_street_components` in the CLI
 */
const COMPONENTS: { key: Exclude<keyof ParsedStreet, 'original'>; label: string }[] = [
    { key: 'generic', label: 'Générique' },
    { key: 'determinant', label: 'Déterminant' },
    { key: 'specific', label: 'Spécifique' },
    { key: 'number', label: 'Numéro' },
    { key: 'number_suffix', label: 'Suffixe' },
    { key: 'orientation', label: 'Orientation' },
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
};

/** Table of street names with one colored column per component, empty when the name lacks it */
const ParsedStreetsTable: React.FC<Props> = ({
    streets,
    caption,
    sources,
    municipalityCode,
    onSelect,
}) => (
    <div className="street-components">
        <table>
            {caption && <caption>{caption}</caption>}
            <thead>
                <tr>
                    {sources && <th>Source</th>}
                    {COMPONENTS.map(({ key, label }) => (
                        <th key={key} className={`street-component-${key}`}>
                            {label}
                        </th>
                    ))}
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
