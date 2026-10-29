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

type UniqueSuggestion = {
    discriminator: string;
    /** Sources having it, e.g. ['RQRR', 'RQA'] */
    sources: string[];
    distanceM: number;
    /** Street names of all its sources */
    title: string;
};

/**
 * Nearest suggestion of each discriminator, keeping the order (nearest first), with all its sources
 * @param suggestions Suggestions of a section, nearest first
 * @returns One suggestion per discriminator, with the title to show
 */
export const uniqueSuggestions = (suggestions: DiscriminatorSuggestion[]): UniqueSuggestion[] => {
    const byDiscriminator = new Map<string, UniqueSuggestion>();
    for (const { discriminator, source, streetName, distanceM } of suggestions) {
        const sourceLabel = source.toUpperCase();
        const line = `${sourceLabel} : ${streetName}, ${Math.round(distanceM)} m`;
        const found = byDiscriminator.get(discriminator);
        if (found) {
            found.title += `\n${line}`;
            found.sources.push(sourceLabel);
        } else {
            byDiscriminator.set(discriminator, {
                discriminator,
                sources: [sourceLabel],
                distanceM,
                title: line,
            });
        }
    }
    return [...byDiscriminator.values()];
};

/**
 * Odonymie Québec discriminators not spelled like a former municipality of Toponymie Québec (ignoring case
 * and spaces), which should not happen: both come from the Commission de toponymie
 * @param qoDiscriminators Discriminators of the Odonymie Québec names of the municipality
 * @param formerMunicipalities Former municipality names of Toponymie Québec
 * @returns The Odonymie Québec discriminators to suggest in addition to the former municipalities
 */
export const qoOnlyDiscriminators = (
    qoDiscriminators: string[],
    formerMunicipalities: string[]
): string[] => {
    const normalize = (name: string) => name.trim().toLowerCase();
    const former = new Set(formerMunicipalities.map(normalize));
    return qoDiscriminators.filter((qo) => !former.has(normalize(qo)));
};

/** Value of the "Autre, spécifier…" option of the discriminator select */
const OTHER = '__other__';

/**
 * Lowercase name without accents and surrounding spaces, to compare discriminators spelled differently
 * @param name Name to normalize
 */
const normalizeName = (name: string): string =>
    name
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .trim()
        .toLowerCase();

/**
 * Odonymie Québec name of a section, from its discriminator: the name whose discriminator contains it or
 * is contained in it, ignoring case and accents (e.g. « Havre-Aubert » for « L'Île-du-Havre-Aubert »),
 * else the name without discriminator, to which the discriminator is to propose
 * @param qoNames Odonymie Québec names of the street, as [normalized, name], e.g. « Chemin Massé (Fatima) »
 * @param discriminator Discriminator of the section
 * @returns The normalized name, undefined when none matches
 */
export const matchingQoName = (
    qoNames: [string, string][],
    discriminator: string
): string | undefined => {
    const wanted = normalizeName(discriminator);
    const withDiscriminator = (name: string) =>
        normalizeName(name.match(/\(([^)]*)\)\s*$/)?.[1] ?? '');
    const matching = qoNames.find(([, name]) => {
        const qo = withDiscriminator(name);
        return wanted !== '' && qo !== '' && (qo.includes(wanted) || wanted.includes(qo));
    });
    return (matching ?? qoNames.find(([, name]) => withDiscriminator(name) === ''))?.[0];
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
 * discriminators near each section are suggested, nearest first, then the former municipalities of
 * Toponymie Québec and the Odonymie Québec discriminators spelled differently (no geometry), each
 * with its source in parentheses. All are in one select, whose « Autre, spécifier… » shows a field to
 * enter any other discriminator. The Odonymie Québec name of each section is the one matching its
 * discriminator (see `matchingQoName`). The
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
    // Former municipalities of Toponymie Québec, for the official spelling (no geometry)
    const [formerMunicipalities, setFormerMunicipalities] = React.useState<string[]>([]);
    // Odonymie Québec names of the street, as [normalized, name]
    const [qoNames, setQoNames] = React.useState<[string, string][]>([]);
    // Whether the discriminator of each section is entered by hand ("Autre, spécifier…")
    const [customs, setCustoms] = React.useState<boolean[]>([]);

    React.useEffect(() => {
        request<[string, string][]>('streetValidation.qoNames', normalized)
            .then(setQoNames)
            .catch((e: Error) => onError(e.message));
    }, [normalized]);

    React.useEffect(() => {
        request<string[]>('streetValidation.qoDiscriminators', null)
            .then(setQoDiscriminators)
            .catch((e: Error) => onError(e.message));
        request<string[]>('streetValidation.formerMunicipalities', municipalityCode)
            .then(setFormerMunicipalities)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode]);

    const setDiscriminator = (index: number, value: string) =>
        setDiscriminators((current) => current.map((d, i) => (i === index ? value : d)));
    // A suggestion sets the discriminator, "Autre, spécifier…" shows the field to enter it
    const choose = (index: number, value: string) => {
        const custom = value === OTHER;
        setCustoms((current) => current.map((c, i) => (i === index ? custom : c)));
        setDiscriminator(index, custom ? '' : value);
    };
    // Normalized Odonymie Québec name associated with the discriminator of the section
    const qoChoice = (index: number) => matchingQoName(qoNames, discriminators[index]);

    React.useEffect(() => {
        request<StreetSection[]>('rqrr.streetSections', { municipalityCode, name: rqrrName })
            .then((found) => {
                setSections(found);
                setDiscriminators(found.map(() => ''));
                setCustoms(found.map(() => false));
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
                qoNormalized: qoChoice(index) ?? null,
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
                    <div className="split-section-discriminator">
                        <select
                            title="Discriminant de la section"
                            value={customs[index] ? OTHER : discriminators[index]}
                            onChange={(e) => choose(index, e.target.value)}
                        >
                            <option value="">Choisir un discriminant…</option>
                            <optgroup label="Près de la section">
                                {uniqueSuggestions(section.discriminators).map((suggestion) => (
                                    <option
                                        key={suggestion.discriminator}
                                        value={suggestion.discriminator}
                                        title={suggestion.title}
                                    >
                                        {suggestion.discriminator} ({suggestion.sources.join(', ')})
                                        · {Math.round(suggestion.distanceM)} m
                                    </option>
                                ))}
                            </optgroup>
                            <optgroup label="Anciennes municipalités">
                                {formerMunicipalities.map((former) => (
                                    <option key={former} value={former}>
                                        {former} (Toponymie Québec)
                                    </option>
                                ))}
                            </optgroup>
                            <optgroup label="Autres discriminants de la municipalité">
                                {qoOnlyDiscriminators(qoDiscriminators, formerMunicipalities).map(
                                    (qo) => (
                                        <option key={qo} value={qo}>
                                            {qo} (Odonymie Québec)
                                        </option>
                                    )
                                )}
                            </optgroup>
                            <option value={OTHER}>Autre, spécifier…</option>
                        </select>
                        {customs[index] && (
                            <WaInput
                                size="s"
                                placeholder="Discriminant, ex. Havre-Aubert"
                                value={discriminators[index]}
                                onInput={(e) =>
                                    setDiscriminator(index, (e.target as HTMLInputElement).value)
                                }
                            />
                        )}
                        <small>
                            Fiche Odonymie Québec :{' '}
                            {qoNames.find(([key]) => key === qoChoice(index))?.[1] ?? 'aucune'}
                        </small>
                    </div>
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
