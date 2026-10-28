import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';
import type { FeatureCollection, MultiLineString } from 'geojson';

import { request } from '../socket.js';

/** Discriminator near a section (rust/backend/src/db/rqrr/section_discriminators.rs) */
type DiscriminatorSuggestion = {
    discriminator: string;
    source: 'rqrr' | 'rqa';
    /** Street name, with its discriminator, of the nearest road segment or address point with it */
    streetName: string;
    distanceM: number;
};

/** Section of a RQRR street in several parts (`rqrr.streetSections`, rust/backend/src/api/rqrr.rs) */
type StreetSection = {
    /** `identifiant_unique_reseau_routier` of the RQRR road segments of the section */
    segmentIds: string[];
    geometry: MultiLineString;
    /** Discriminators near the section, nearest first */
    discriminators: DiscriminatorSuggestion[];
};

/**
 * Nearest suggestion of each discriminator, keeping the order (nearest first), with the street names
 * of all its sources as title
 * @param suggestions Suggestions of a section, nearest first
 * @returns One suggestion per discriminator, with the title to show
 */
export const uniqueSuggestions = (
    suggestions: DiscriminatorSuggestion[]
): { discriminator: string; distanceM: number; title: string }[] => {
    const byDiscriminator = new Map<
        string,
        { discriminator: string; distanceM: number; title: string }
    >();
    for (const { discriminator, source, streetName, distanceM } of suggestions) {
        const line = `${source.toUpperCase()} : ${streetName}, ${Math.round(distanceM)} m`;
        const found = byDiscriminator.get(discriminator);
        if (found) {
            found.title += `\n${line}`;
        } else {
            byDiscriminator.set(discriminator, { discriminator, distanceM, title: line });
        }
    }
    return [...byDiscriminator.values()];
};

/** Colors of the sections on the map and in the form, in the sections order (west to east) */
export const SECTION_COLORS = ['#ff6d00', '#00b8d4', '#aa00ff', '#64dd17', '#ffd600', '#d50000'];

/**
 * Sections as a GeoJSON FeatureCollection, with the color of each section as `color` property
 * @param sections Sections of the street, west to east
 * @returns Lines of the sections
 */
export const sectionsCollection = (sections: StreetSection[]): FeatureCollection => ({
    type: 'FeatureCollection',
    features: sections.map((section, index) => ({
        type: 'Feature',
        geometry: section.geometry,
        properties: { color: SECTION_COLORS[index % SECTION_COLORS.length] },
    })),
});

/**
 * Whether the discriminators can be saved: all entered, all distinct (ignoring case and spaces)
 * @param discriminators Discriminator of each section
 * @returns True when every section has its own discriminator
 */
export const areDiscriminatorsValid = (discriminators: string[]): boolean => {
    const normalized = discriminators.map((d) => d.trim().toLowerCase());
    return normalized.every((d) => d !== '') && new Set(normalized).size === normalized.length;
};

type SplitStreetProps = {
    municipalityCode: number;
    /** Normalized name of the street in the validation session */
    normalized: string;
    rqrrName: string;
    /** Called with the sections to show on the map, undefined when the form closes */
    onSectionsChange: (sections: FeatureCollection | undefined) => void;
    /** Called with the summary returned by the split action */
    onSplit: (summary: unknown) => void;
    onCancel: () => void;
    onError: (message: string) => void;
};

/**
 * Form to split a RQRR street in several parts (more than 100 m apart) into one combined street per
 * section, asking a discriminator for each section, e.g. « Havre-Aubert ». The RQRR and RQA
 * discriminators near each section are suggested, nearest first, then all the Odonymie Québec
 * discriminators of the municipality (no geometry). Any other discriminator can be entered. The Odonymie
 * Québec name of each section is chosen among the names of the street, whatever their discriminator. The
 * sections are colored the same way on the map. The discriminators are to propose to the RQRR, and to
 * Odonymie Québec when its name differs.
 * @param props.municipalityCode Code of the municipality
 * @param props.normalized Normalized name of the street in the validation session
 * @param props.rqrrName RQRR name of the street
 * @param props.onSectionsChange Called with the sections to show on the map
 * @param props.onSplit Called with the summary returned by the split action
 * @param props.onCancel Called when the user cancels
 * @param props.onError Called with the server error message
 */
const SplitStreet = ({
    municipalityCode,
    normalized,
    rqrrName,
    onSectionsChange,
    onSplit,
    onCancel,
    onError,
}: SplitStreetProps): JSX.Element => {
    const [sections, setSections] = React.useState<StreetSection[]>([]);
    const [discriminators, setDiscriminators] = React.useState<string[]>([]);
    const [saving, setSaving] = React.useState(false);
    // Discriminators of the Odonymie Québec names of the municipality, suggested for each section
    const [qoDiscriminators, setQoDiscriminators] = React.useState<string[]>([]);
    // Odonymie Québec names of the street, as [normalized, name], and the normalized one of each section
    const [qoNames, setQoNames] = React.useState<[string, string][]>([]);
    const [qoChoices, setQoChoices] = React.useState<string[]>([]);

    React.useEffect(() => {
        request<[string, string][]>('streetValidation.qoNames', normalized)
            .then(setQoNames)
            .catch((e: Error) => onError(e.message));
    }, [normalized]);

    React.useEffect(() => {
        request<string[]>('streetValidation.qoDiscriminators', null)
            .then(setQoDiscriminators)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode]);

    const setDiscriminator = (index: number, value: string) =>
        setDiscriminators((current) => current.map((d, i) => (i === index ? value : d)));

    React.useEffect(() => {
        request<StreetSection[]>('rqrr.streetSections', { municipalityCode, name: rqrrName })
            .then((found) => {
                setSections(found);
                setDiscriminators(found.map(() => ''));
                setQoChoices(found.map(() => ''));
                onSectionsChange(sectionsCollection(found));
            })
            .catch((e: Error) => onError(e.message));
        return () => onSectionsChange(undefined);
    }, [municipalityCode, rqrrName]);

    const split = () => {
        setSaving(true);
        request('streetValidation.action', {
            normalized,
            action: 'split',
            sections: sections.map((section, index) => ({
                discriminator: discriminators[index].trim(),
                segmentIds: section.segmentIds,
                qoNormalized: qoChoices[index] || null,
            })),
        })
            .then(onSplit)
            .catch((e: Error) => onError(e.message))
            .finally(() => setSaving(false));
    };

    return (
        <div className="split-street">
            <h3>Scinder {rqrrName}</h3>
            {sections.map((section, index) => (
                <div key={section.segmentIds[0]} className="split-section">
                    <span
                        className="split-section-color"
                        style={{ background: SECTION_COLORS[index % SECTION_COLORS.length] }}
                    />
                    <WaInput
                        size="s"
                        placeholder="Discriminant, ex. Havre-Aubert"
                        value={discriminators[index]}
                        onInput={(e) =>
                            setDiscriminator(index, (e.target as HTMLInputElement).value)
                        }
                    />
                    {uniqueSuggestions(section.discriminators).map((suggestion) => (
                        <button
                            key={suggestion.discriminator}
                            type="button"
                            className="street-action"
                            title={suggestion.title}
                            onClick={() => setDiscriminator(index, suggestion.discriminator)}
                        >
                            {suggestion.discriminator} · {Math.round(suggestion.distanceM)} m
                        </button>
                    ))}
                    {qoDiscriminators.map((qo) => (
                        <button
                            key={qo}
                            type="button"
                            className="street-action"
                            title="Discriminant d'Odonymie Québec"
                            onClick={() => setDiscriminator(index, qo)}
                        >
                            {qo}
                        </button>
                    ))}
                    <select
                        title="Fiche d'Odonymie Québec de la section"
                        value={qoChoices[index]}
                        onChange={(e) =>
                            setQoChoices((current) =>
                                current.map((c, i) => (i === index ? e.target.value : c))
                            )
                        }
                    >
                        <option value="">Aucune fiche Odonymie Québec</option>
                        {qoNames.map(([key, name]) => (
                            <option key={key} value={key}>
                                {name}
                            </option>
                        ))}
                    </select>
                </div>
            ))}
            <WaButton
                size="s"
                loading={saving}
                disabled={sections.length < 2 || !areDiscriminatorsValid(discriminators)}
                onClick={split}
            >
                Scinder
            </WaButton>
            <WaButton size="s" appearance="plain" onClick={onCancel}>
                Annuler
            </WaButton>
        </div>
    );
};

export default SplitStreet;
