import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';
import type { FeatureCollection, MultiLineString } from 'geojson';

import i18n from '../i18n.js';
import { request } from '../socket.js';

/** Discriminator near a section (rust/backend/src/db/rqrr/section_discriminators.rs) */
type DiscriminatorSuggestion = {
    discriminator: string;
    /** `district` for a district or arrondissement crossed by the section */
    source: 'rqrr' | 'rqa' | 'district';
    /**
     * Street name, with its discriminator, of the nearest road segment or address point with it; kind of the
     * district (ex: `former_municipality`, `arrondissement`)
     */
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
    /** Distance, in meters, to each section of the street, in the sections order (0 to itself) */
    distancesM: number[];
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
        const sourceLabel =
            source === 'district' ? i18n.t('splitStreet.district') : source.toUpperCase();
        const line = i18n.t('splitStreet.suggestionTitle', {
            source: sourceLabel,
            name: streetName,
            distance: Math.round(distanceM),
        });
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
 * Whether the discriminators can be saved: all entered, at least two distinct (ignoring case and spaces).
 * Sections with the same discriminator are one combined street (see `mergedSections`).
 * @param discriminators Discriminator of each section
 * @returns True when the street is split in at least two combined streets
 */
export const areDiscriminatorsValid = (discriminators: string[]): boolean => {
    const normalized = discriminators.map((d) => d.trim().toLowerCase());
    return normalized.every((d) => d !== '') && new Set(normalized).size > 1;
};

/**
 * Up to this distance, in meters, two sections are proposed as parts of the same street, interrupted e.g. by
 * a park or a highway, which the user confirms. Chosen by us: the homonyms of the former municipalities of
 * Laval are farther apart.
 */
export const SAME_STREET_MAX_GAP_METERS = 1000;

/**
 * Discriminator proposed for each section: the sections closer than `SAME_STREET_MAX_GAP_METERS`, or with
 * the same nearest discriminator, form a group, whose discriminator is the nearest of its sections
 * @param sections Sections of the street
 * @returns The discriminator of each section, empty for a group without any discriminator near it
 */
export const proposedDiscriminators = (sections: StreetSection[]): string[] => {
    const groups = sections.map((_, index) => index);
    const groupOf = (index: number): number =>
        groups[index] === index ? index : groupOf(groups[index]);
    sections.forEach((section, i) =>
        sections.forEach((other, j) => {
            const sameNearest =
                section.discriminators.length > 0 &&
                section.discriminators[0].discriminator === other.discriminators[0]?.discriminator;
            if (section.distancesM[j] <= SAME_STREET_MAX_GAP_METERS || sameNearest) {
                groups[groupOf(j)] = groupOf(i);
            }
        })
    );
    return sections.map((_, index) => {
        const nearest = sections
            .filter((_, other) => groupOf(other) === groupOf(index))
            .flatMap((section) => section.discriminators.slice(0, 1))
            .sort((a, b) => a.distanceM - b.distanceM)[0];
        return nearest?.discriminator ?? '';
    });
};

/**
 * Sections of the split action: the sections with the same discriminator (ignoring case and spaces) are
 * merged, with the spelling of the first one
 * @param sections Segment ids of each section
 * @param discriminators Discriminator of each section
 * @returns One section per discriminator, in the order of their first section
 */
export const mergedSections = (
    sections: { segmentIds: string[] }[],
    discriminators: string[]
): { discriminator: string; segmentIds: string[] }[] => {
    const merged = new Map<string, { discriminator: string; segmentIds: string[] }>();
    sections.forEach((section, index) => {
        const discriminator = discriminators[index].trim();
        const key = discriminator.toLowerCase();
        const found = merged.get(key);
        if (found) {
            found.segmentIds.push(...section.segmentIds);
        } else {
            merged.set(key, { discriminator, segmentIds: [...section.segmentIds] });
        }
    });
    return [...merged.values()];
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
    /** Called when the user confirms that the sections are one street, resolved once saved */
    onKeep: () => Promise<unknown>;
    /** Called when the user leaves the street for later, resolved once saved; undefined to hide the button */
    onSkip?: () => Promise<unknown>;
    onCancel: () => void;
    onError: (message: string) => void;
};

/**
 * Form to split a RQRR street in several parts (more than 100 m apart) into one combined street per
 * discriminator, asking a discriminator for each section, e.g. « Havre-Aubert ». The sections with the same
 * discriminator are one combined street. The discriminators are prefilled (see `proposedDiscriminators`), and
 * each section tells the sections near it, to confirm that they are the same street. The RQRR and RQA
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
 * @param props.onKeep Called when the user confirms that the sections are one street
 * @param props.onSkip Called when the user leaves the street for later
 * @param props.onCancel Called when the user cancels
 * @param props.onError Called with the server error message
 */
const SplitStreet = ({
    municipalityCode,
    normalized,
    rqrrName,
    onSectionsChange,
    onSplit,
    onKeep,
    onSkip,
    onCancel,
    onError,
}: SplitStreetProps): JSX.Element => {
    const { t } = useTranslation();
    const [sections, setSections] = React.useState<StreetSection[]>([]);
    const [discriminators, setDiscriminators] = React.useState<string[]>([]);
    // Action waiting for the server, whose button shows a spinner while the others are disabled
    const [saving, setSaving] = React.useState<'split' | 'keep' | 'skip'>();
    const save = (action: 'keep' | 'skip', onAction: () => Promise<unknown>) => {
        setSaving(action);
        onAction().finally(() => setSaving(undefined));
    };
    // Discriminators of the Odonymie Québec names of the municipality, suggested for each section
    const [qoDiscriminators, setQoDiscriminators] = React.useState<string[]>([]);
    // Former municipalities of Toponymie Québec, for the official spelling (no geometry)
    const [formerMunicipalities, setFormerMunicipalities] = React.useState<string[]>([]);
    // Odonymie Québec names of the street, as [normalized, name]
    const [qoNames, setQoNames] = React.useState<[string, string][]>([]);
    // Whether the discriminator of each section is entered by hand ("Autre, spécifier…")
    const [customs, setCustoms] = React.useState<boolean[]>([]);

    React.useEffect(() => {
        request<[string, string][]>('streetValidation.qoNames', { municipalityCode, normalized })
            .then(setQoNames)
            .catch((e: Error) => onError(e.message));
    }, [municipalityCode, normalized]);

    React.useEffect(() => {
        request<string[]>('streetValidation.qoDiscriminators', municipalityCode)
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
        // Ignore the sections of a street replaced by another one, or received after the form closed
        let current = true;
        request<StreetSection[]>('rqrr.streetSections', { municipalityCode, name: rqrrName })
            .then((found) => {
                if (!current) {
                    return;
                }
                const proposed = proposedDiscriminators(found);
                setSections(found);
                setDiscriminators(proposed);
                // A discriminator proposed from another section of its group may not be near this one
                setCustoms(
                    found.map(
                        (section, index) =>
                            proposed[index] !== '' &&
                            !section.discriminators.some((d) => d.discriminator === proposed[index])
                    )
                );
                onSectionsChange(sectionsCollection(found));
            })
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
            onSectionsChange(undefined);
        };
    }, [municipalityCode, rqrrName]);

    const split = () => {
        setSaving('split');
        request('streetValidation.action', {
            municipalityCode,
            normalized,
            action: 'split',
            sections: mergedSections(sections, discriminators).map((section) => ({
                ...section,
                qoNormalized: matchingQoName(qoNames, section.discriminator) ?? null,
            })),
        })
            .then(onSplit)
            .catch((e: Error) => onError(e.message))
            .finally(() => setSaving(undefined));
    };

    return (
        <div className="split-street">
            <h3>{t('splitStreet.title', { name: rqrrName })}</h3>
            {sections.map((section, index) => (
                <div key={section.segmentIds[0]} className="split-section">
                    <span
                        className="split-section-color"
                        style={{ background: SECTION_COLORS[index % SECTION_COLORS.length] }}
                    />
                    <div className="split-section-discriminator">
                        <select
                            title={t('splitStreet.discriminator')}
                            value={customs[index] ? OTHER : discriminators[index]}
                            onChange={(e) => choose(index, e.target.value)}
                        >
                            <option value="">{t('splitStreet.choose')}</option>
                            <optgroup label={t('splitStreet.near')}>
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
                            <optgroup label={t('splitStreet.formerMunicipalities')}>
                                {formerMunicipalities.map((former) => (
                                    <option key={former} value={former}>
                                        {former} (Toponymie Québec)
                                    </option>
                                ))}
                            </optgroup>
                            <optgroup label={t('splitStreet.otherDiscriminators')}>
                                {qoOnlyDiscriminators(qoDiscriminators, formerMunicipalities).map(
                                    (qo) => (
                                        <option key={qo} value={qo}>
                                            {qo} (Odonymie Québec)
                                        </option>
                                    )
                                )}
                            </optgroup>
                            <option value={OTHER}>{t('splitStreet.other')}</option>
                        </select>
                        {customs[index] && (
                            <WaInput
                                size="s"
                                placeholder={t('splitStreet.placeholder')}
                                value={discriminators[index]}
                                onInput={(e) =>
                                    setDiscriminator(index, (e.target as HTMLInputElement).value)
                                }
                            />
                        )}
                        {section.distancesM.map(
                            (distanceM, other) =>
                                other !== index &&
                                distanceM <= SAME_STREET_MAX_GAP_METERS && (
                                    <small key={other} className="split-section-near">
                                        {t('splitStreet.nearSection', {
                                            distance: Math.round(distanceM),
                                        })}
                                        <span
                                            className="split-section-color"
                                            style={{
                                                background:
                                                    SECTION_COLORS[other % SECTION_COLORS.length],
                                            }}
                                        />
                                        {t('splitStreet.sameStreet')}
                                    </small>
                                )
                        )}
                        <small>
                            {t('splitStreet.qoRecord', {
                                name:
                                    qoNames.find(([key]) => key === qoChoice(index))?.[1] ??
                                    t('splitStreet.none'),
                            })}
                        </small>
                    </div>
                </div>
            ))}
            <WaButton
                size="s"
                loading={saving === 'split'}
                disabled={
                    saving !== undefined ||
                    sections.length < 2 ||
                    !areDiscriminatorsValid(discriminators)
                }
                onClick={split}
            >
                {t('splitStreet.split')}
            </WaButton>
            <WaButton
                size="s"
                appearance="outlined"
                loading={saving === 'keep'}
                disabled={saving !== undefined}
                onClick={() => save('keep', onKeep)}
            >
                {t('splitStreet.oneStreet')}
            </WaButton>
            {onSkip && (
                <WaButton
                    size="s"
                    appearance="outlined"
                    loading={saving === 'skip'}
                    disabled={saving !== undefined}
                    onClick={() => save('skip', onSkip)}
                >
                    {t('splitStreet.skip')}
                </WaButton>
            )}
            <WaButton size="s" appearance="plain" onClick={onCancel}>
                {t('common.cancel')}
            </WaButton>
        </div>
    );
};

export default SplitStreet;
