import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import i18n from '../i18n.js';
import { request } from '../socket.js';
import OsmNameFix from './OsmNameFix.js';
import ParsedStreetsTable, { type ParsedStreet } from './ParsedStreetsTable.js';
import StreetDifferenceActions, { type DecisionChange } from './StreetDifferenceActions.js';

/** Difference of a street with the other source (see `OsmMismatchReason` in rust/backend/src/db/rqrr/osm_mismatch_reason.rs) */
export type OsmMismatchReason = {
    /** Municipality of the side of the road segment, or of the OSM street */
    municipality_code: number;
    /** What differs (see `OsmMismatchKind`); its text is the `osmMismatchReasons` translation of this name */
    kind:
        | 'place_missing'
        | 'place_name'
        | 'geometry'
        | 'other_geometry'
        | 'missing'
        | 'osm_missing_discriminator'
        | 'different_name';
    name: string;
    /** Name of the street of the other source covering most of this one, null when none is near */
    other_name: string | null;
    /** Whether `name` is the OSM `official_name` */
    is_official_name: boolean;
    /** Whether `other_name` is the OSM `official_name` */
    other_is_official_name: boolean;
    /** Whether `name` names a place (island, lake...), compared with the OSM places: `other_name` is then the nearest one */
    is_place: boolean;
    /** Length farther than 20 m from the streets of the other source with the same name, null when it has none */
    outside_meters: number | null;
    /** Length of the streets of the other source with the same name near this one farther than 20 m from the
     * streets of this source, null without such a street */
    other_outside_meters: number | null;
    /** Components of `name`, null when it cannot be parsed */
    street: ParsedStreet | null;
    /** Components of the Odonymie Québec odonyms of the municipality with this name, with any discriminator */
    qo_streets: ParsedStreet[];
    /** Components of `other_name` */
    other_street: ParsedStreet | null;
    /** Whether the OSM street has `official_name`, `official_name:left` and `official_name:right` tags refused
     * because they do not agree: its `name` was compared instead */
    osm_official_names_disagree: boolean;
};

const SOURCE_LABELS = { rqrr: 'RQRR', osm: 'OSM', qo: 'QO' };

/**
 * Text telling what differs and, for an OSM street, what to correct in OSM, e.g.
 * "Nom différent : OSM « Chemin Principal », RQRR « Route 199 (Fatima) ». Corriger name=Route 199 et official_name=…".
 * An OSM name taken from `official_name` is labelled with the tag, the editors showing `name` first.
 * A missing discriminator is corrected as told by `missingDiscriminatorFix`.
 * @param reason Difference with the other source
 * @param source Source of the street
 */
const describeDifference = (reason: OsmMismatchReason, source: 'rqrr' | 'osm'): string => {
    const own = SOURCE_LABELS[source];
    const other = SOURCE_LABELS[source === 'rqrr' ? 'osm' : 'rqrr'];
    const official = (isOfficialName: boolean) => (isOfficialName ? ' official_name' : '');
    if (reason.is_place) {
        return reason.other_name === null
            ? i18n.t('osmMismatchReasons.place_missing', { name: reason.name })
            : i18n.t('osmMismatchReasons.place_name', {
                  name: reason.name,
                  osm: `OSM${official(reason.other_is_official_name)}`,
                  otherName: reason.other_name,
              });
    }
    // A different name here comes first: the streets with the same name may be elsewhere in the municipality
    if (reason.kind === 'other_geometry') {
        return i18n.t('osmMismatchReasons.other_geometry', {
            meters: Math.round(reason.other_outside_meters ?? 0),
            name: reason.name,
            other,
        });
    }
    if (reason.other_name === null || reason.other_name === reason.name) {
        return reason.outside_meters !== null
            ? i18n.t('osmMismatchReasons.geometry', {
                  meters: Math.round(reason.outside_meters),
                  name: reason.name,
                  other,
              })
            : i18n.t('osmMismatchReasons.missing', { other });
    }
    const withoutDiscriminator = reason.other_name.replace(/ \([^)]*\)$/, '');
    const officialName =
        withoutDiscriminator !== reason.other_name
            ? i18n.t('osmMismatchReasons.andOfficialName', { name: reason.other_name })
            : '';
    const fix =
        source !== 'osm'
            ? ''
            : reason.is_official_name
              ? i18n.t('osmMismatchReasons.fixOfficialName', { name: reason.other_name })
              : withoutDiscriminator === reason.name
                ? ''
                : // Same letters: only the spelling (e.g. the case of the determinant) is to correct
                  withoutDiscriminator.toLowerCase() === reason.name.toLowerCase()
                  ? i18n.t('osmMismatchReasons.fixName', {
                        name: withoutDiscriminator,
                        officialName,
                    })
                  : i18n.t('osmMismatchReasons.fixNameOrKeep', {
                        name: withoutDiscriminator,
                        officialName,
                        otherName: reason.other_name,
                    });
    return `${i18n.t('osmMismatchReasons.different_name', {
        own: `${own}${official(reason.is_official_name)}`,
        name: reason.name,
        other: `${other}${official(reason.other_is_official_name)}`,
        otherName: reason.other_name,
    })}${fix}`;
};

/**
 * Text telling what differs (see `describeDifference`), and that the official name tags of the OSM street were
 * refused when they do not agree: the difference then names its `name`, not the tags to correct
 * @param reason Difference with the other source
 * @param source Source of the street
 */
export const describeOsmMismatch = (reason: OsmMismatchReason, source: 'rqrr' | 'osm'): string =>
    `${describeDifference(reason, source)}${
        reason.osm_official_names_disagree ? i18n.t('osmMismatchReasons.officialNamesDisagree') : ''
    }`;

/**
 * Correction of the OSM street whose name lacks only the RQRR discriminator, null otherwise
 * @param reason Difference with the other source
 * @param source Source of the selected street
 */
export const missingDiscriminatorFix = (
    reason: OsmMismatchReason,
    source: 'rqrr' | 'osm'
): string | null => {
    if (reason.kind !== 'osm_missing_discriminator') {
        return null;
    }
    return i18n.t('osmMismatchReasons.osm_missing_discriminator', {
        name: source === 'rqrr' ? reason.name : reason.other_name,
    });
};

/**
 * RQRR name with its discriminator to put in the OSM `official_name`, null when the RQRR name has no discriminator
 * or when it is a place
 * @param reason Difference with the other source
 * @param source Source of the selected street
 */
export const officialNameToCopy = (
    reason: OsmMismatchReason,
    source: 'rqrr' | 'osm'
): string | null => {
    const rqrrName = source === 'rqrr' ? reason.name : reason.other_name;
    return !reason.is_place && rqrrName !== null && / \([^)]*\)$/.test(rqrrName) ? rqrrName : null;
};

/** RQRR street with a wrong discriminator and the OSM street having the right one */
export type StreetsToAttach = { rqrrStreet: ParsedStreet; osmStreet: ParsedStreet };

/**
 * RQRR street whose road segments are to attach to an OSM street: the OSM street they lie along has, as
 * `official_name`, the RQRR name with another discriminator. The discriminator of the RQRR is then wrong on
 * these road segments, or the one of OSM is.
 * @param reason Difference with the other source
 * @param source Source of the selected street
 * @returns Both streets, null when the difference is another one
 */
export const streetsToAttach = (
    reason: OsmMismatchReason,
    source: 'rqrr' | 'osm'
): StreetsToAttach | null => {
    const [rqrrStreet, osmStreet, osmIsOfficialName] =
        source === 'rqrr'
            ? [reason.street, reason.other_street, reason.other_is_official_name]
            : [reason.other_street, reason.street, reason.is_official_name];
    if (
        reason.kind !== 'different_name' ||
        !osmIsOfficialName ||
        !rqrrStreet ||
        !osmStreet?.discriminator
    ) {
        return null;
    }
    const withoutDiscriminator = (normalized: string) => normalized.replace(/ \([^)]*\)$/, '');
    return rqrrStreet.normalized !== osmStreet.normalized &&
        withoutDiscriminator(rqrrStreet.normalized) === withoutDiscriminator(osmStreet.normalized)
        ? { rqrrStreet, osmStreet }
        : null;
};

/**
 * Makes the road segments of the RQRR street lying along the OSM street a section of its combined street
 * @param municipalityCode Municipality of the streets
 * @param streets RQRR street and OSM street to attach its road segments to
 */
export const attachToOsmStreet = (
    municipalityCode: number,
    { rqrrStreet, osmStreet }: StreetsToAttach
): Promise<unknown> =>
    request('streetValidation.action', {
        municipalityCode,
        normalized: rqrrStreet.normalized,
        action: 'attach',
        target: osmStreet.normalized,
    });

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Ids of the streets of the same source selected with the selected one */
    groupIds: number[];
    /** Whether the selected streets are a group: an action applies to all of them, and to none otherwise */
    isGrouped: boolean;
    /** Changes after each OSM streets download, to compare again */
    osmStreetsVersion: unknown;
    /** Called after the difference of the street is ignored or reported, or its name corrected in OSM (`saved`),
     * or no longer */
    onIgnoredChange: (change: DecisionChange) => void;
    onError: (message: string) => void;
};

/**
 * Differences of the selected RQRR road segment or OSM street with the other source, nothing when it matches
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.groupIds Ids of the streets selected with the selected one
 * @param props.isGrouped Whether the selected streets are a group
 * @param props.osmStreetsVersion Changes after each OSM streets download
 * @param props.onIgnoredChange Called after the difference of the street is ignored or reported, or its name
 * corrected in OSM, or no longer
 * @param props.onError Called with the server error message
 */
const OsmMismatchReasons = ({
    source,
    id,
    groupIds,
    isGrouped,
    osmStreetsVersion,
    onIgnoredChange,
    onError,
}: Props): JSX.Element | null => {
    const { t } = useTranslation();
    const [reasons, setReasons] = React.useState<OsmMismatchReason[]>([]);
    // Incremented after the difference is ignored or no longer ignored, to compare again
    const [ignoredVersion, setIgnoredVersion] = React.useState(0);

    React.useEffect(() => {
        setReasons([]);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<OsmMismatchReason[]>('rqrr.osmMismatch', { source, id })
            .then((found) => current && setReasons(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, osmStreetsVersion, ignoredVersion, onError]);

    const ignoreDifference = (
        <StreetDifferenceActions
            source={source}
            id={id}
            groupIds={groupIds}
            isGrouped={isGrouped}
            hasDifference={reasons.length > 0}
            missesDiscriminator={reasons.some(
                (reason) => missingDiscriminatorFix(reason, source) !== null
            )}
            onChange={(change) => {
                setIgnoredVersion((version) => version + 1);
                onIgnoredChange(change);
            }}
            onError={onError}
        />
    );
    const attach = (municipalityCode: number, streets: StreetsToAttach) =>
        attachToOsmStreet(municipalityCode, streets)
            .then(() => {
                setIgnoredVersion((version) => version + 1);
                onIgnoredChange('saved');
            })
            .catch((e: Error) => onError(e.message));
    if (reasons.length === 0) {
        return ignoreDifference;
    }
    const other = source === 'rqrr' ? 'osm' : 'rqrr';
    return (
        <>
            {reasons.map((reason) => {
                // The selected street, then the other source street when its name differs
                const rows = [
                    { source, street: reason.street },
                    ...(reason.other_name !== reason.name
                        ? [{ source: other, street: reason.other_street }]
                        : []),
                    ...reason.qo_streets.map((street) => ({ source: 'qo' as const, street })),
                ].filter(
                    (row): row is { source: 'rqrr' | 'osm' | 'qo'; street: ParsedStreet } =>
                        row.street != null
                );
                const toAttach = streetsToAttach(reason, source);
                return (
                    <React.Fragment key={reason.name}>
                        <p className="error">{describeOsmMismatch(reason, source)}</p>
                        {officialNameToCopy(reason, source) && (
                            <WaButton
                                size="s"
                                appearance="outlined"
                                title={officialNameToCopy(reason, source) ?? undefined}
                                onClick={() =>
                                    navigator.clipboard
                                        .writeText(officialNameToCopy(reason, source) ?? '')
                                        .catch((error: Error) => onError(error.message))
                                }
                            >
                                {t('osmMismatchReasons.copyOfficialName')}
                            </WaButton>
                        )}
                        {toAttach && (
                            <WaButton
                                size="s"
                                appearance="outlined"
                                title={t('osmMismatchReasons.attachTitle')}
                                onClick={() => attach(reason.municipality_code, toAttach)}
                            >
                                {t('osmMismatchReasons.attach', {
                                    name: toAttach.osmStreet.original,
                                })}
                            </WaButton>
                        )}
                        {missingDiscriminatorFix(reason, source) && (
                            <p className="error">
                                <small>{missingDiscriminatorFix(reason, source)}</small>
                            </p>
                        )}
                        <ParsedStreetsTable
                            streets={rows.map((row) => row.street)}
                            sources={rows.map((row) => SOURCE_LABELS[row.source])}
                        />
                    </React.Fragment>
                );
            })}
            {source === 'osm' &&
                reasons.some(
                    (reason) =>
                        reason.kind === 'different_name' ||
                        reason.kind === 'osm_missing_discriminator'
                ) && (
                    <OsmNameFix
                        id={id}
                        onFixed={() => {
                            setIgnoredVersion((version) => version + 1);
                            onIgnoredChange('saved');
                        }}
                        onError={onError}
                    />
                )}
            {ignoreDifference}
        </>
    );
};

export default OsmMismatchReasons;
