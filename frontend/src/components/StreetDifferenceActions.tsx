import React from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaTextarea from '@awesome.me/webawesome/dist/react/textarea/index.js';

import { request } from '../socket.js';

/** Correction reported (`Report` in rust/backend/src/db/rqrr/reported_differences.rs) */
type Report = {
    kind:
        | 'removed'
        | 'geometry'
        | 'missing_discriminator'
        | 'qo_discriminator'
        | 'odonym'
        | 'other_street'
        | 'missing'
        | 'osm_fix';
    note: string | null;
};

/** Choices of the menu: ignore the difference, or report a correction */
type Choice = 'ignore' | Report['kind'];

/** Saved choice with its note */
type Decision = { choice: Choice; note: string | null };

/** Label of ignoring an OSM street whose name differs: kept as is, not reported to the ministry */
const KEEP_OSM_LABEL = 'Conserver dans OSM, ignorer manquant dans le RQRR';

/** Labels of the choices of each source, and of the saved state */
const CHOICES: Record<'rqrr' | 'osm', Partial<Record<Choice, string>>> = {
    rqrr: {
        ignore: 'Ignorer la différence (acceptée)',
        removed: 'Signaler au MTMD : tronçon inexistant',
        geometry: 'Signaler au MTMD : géométrie à corriger (en partie disparu ou mal placé)',
        missing_discriminator: 'Signaler au MTMD : discriminant manquant (à donner dans la note)',
        qo_discriminator: 'Signaler au MTMD : discriminant différent dans Odonymie Québec',
        odonym: 'Signaler au MTMD : odonyme non standard ou incorrect',
        other_street: 'Signaler au MTMD : nom de rue incorrect (à donner dans la note)',
    },
    osm: {
        ignore: 'Ignorer la différence (acceptée)',
        missing: 'Signaler au MTMD : tronçon manquant dans le RQRR',
        osm_fix: 'À corriger dans OSM',
    },
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Ids of the streets of the same source selected with this one (shift-clicks on the map) */
    groupIds: number[];
    /**
     * Whether the selected streets are a group: a decision is saved or cancelled for all of them, with the same
     * note, as one correction. Otherwise, no decision can be saved or cancelled while several streets are
     * selected.
     */
    isGrouped: boolean;
    /**
     * Whether the street differs from the other source, to offer the choices of an OSM street. A RQRR segment
     * can always be reported, e.g. a short segment that does not exist next to an OSM street of the same name.
     * An ignored difference is no longer found: the choices are then offered only when a decision is saved,
     * to add the other kind.
     */
    hasDifference: boolean;
    /**
     * Whether the street differs from the other source by its geometry, to offer to ignore it. When
     * false, an OSM street can still be kept as is (`KEEP_OSM_LABEL`), e.g. a usual name missing from
     * the RQRR.
     */
    hasGeometryDifference: boolean;
    /** Called after the difference is ignored or reported, or no longer, to compare again */
    /** Whether the OSM name lacks the RQRR discriminator, which is to correct in OSM and cannot be ignored */
    missesDiscriminator: boolean;
    onChange: () => void;
    onError: (message: string) => void;
};

/**
 * Menu of what to do with the difference of a RQRR road segment or OSM street with the other source:
 * ignore it (see `ignored_differences`), e.g. a RQRR segment going on past the end of the OSM street on a
 * service track, or report a correction with a note (see `reported_differences`): to the ministry, a RQRR
 * segment that no longer exists (e.g. eroded by the shore) or whose geometry is wrong, or an OSM street
 * missing from the RQRR; or an OSM street to correct in OSM, to share the edits between people or over
 * time. A difference can be both ignored and reported, e.g. a geometry difference accepted and a
 * discriminator to correct; each saved decision is shown with a button to cancel it.
 * @param props.source Source of the street
 * @param props.id Id of the RQRR road segment or of the OSM street
 * @param props.groupIds Ids of the streets selected with this one
 * @param props.isGrouped Whether the selected streets are a group, which get the same decisions
 * @param props.hasDifference Whether the street differs from the other source
 * @param props.hasGeometryDifference Whether the street differs from the other source by its geometry
 * @param props.missesDiscriminator Whether the OSM name lacks the RQRR discriminator
 * @param props.onChange Called after the change
 * @param props.onError Called with the server error message
 */
const StreetDifferenceActions = ({
    source,
    id,
    groupIds,
    isGrouped,
    hasDifference,
    hasGeometryDifference,
    missesDiscriminator,
    onChange,
    onError,
}: Props): React.JSX.Element | null => {
    // Saved decisions, at most a ignored difference and a report, undefined while loading
    const [saved, setSaved] = React.useState<Decision[]>();
    const [choice, setChoice] = React.useState<Choice | ''>('');
    const [note, setNote] = React.useState('');

    React.useEffect(() => {
        setSaved(undefined);
        setChoice('');
        setNote('');
        // Ignore responses of streets replaced by a newer one
        let current = true;
        Promise.all([
            request<boolean>('rqrr.ignoredDifference', { source, id }),
            request<Report | null>('rqrr.report', { source, id }),
        ])
            .then(([ignored, report]) => {
                if (current) {
                    setSaved([
                        ...(ignored ? [{ choice: 'ignore' as const, note: null }] : []),
                        ...(report ? [{ choice: report.kind, note: report.note }] : []),
                    ]);
                }
            })
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, onError]);

    // Save the decision, or cancel it when `cancel` is true; a report replaces the saved one
    const save = (decision: Decision, cancel = false) => {
        const isIgnore = decision.choice === 'ignore';
        const change = (id: number) =>
            isIgnore
                ? request<null>('rqrr.setDifferenceIgnored', { source, id, ignored: !cancel })
                : request<null>('rqrr.setReport', {
                      source,
                      id,
                      report: cancel ? null : { kind: decision.choice, note: decision.note },
                  });
        Promise.all([id, ...groupIds].map(change))
            .then(() => {
                setSaved((current) => [
                    ...(current ?? []).filter((other) => (other.choice === 'ignore') !== isIgnore),
                    ...(cancel ? [] : [decision]),
                ]);
                setChoice('');
                setNote('');
                onChange();
            })
            .catch((e: Error) => onError(e.message));
    };

    // Label of each choice, without ignoring a RQRR segment differing only by its name
    const labels: Partial<Record<Choice, string>> = { ...CHOICES[source] };
    if (!hasGeometryDifference) {
        if (source === 'osm') {
            labels.ignore = KEEP_OSM_LABEL;
        } else {
            delete labels.ignore;
        }
    }
    if (missesDiscriminator) {
        delete labels.ignore;
    }

    if (saved === undefined) {
        return null;
    }
    // Only the kind of decision not saved yet can be added: ignoring the difference or a report
    const hasIgnore = saved.some((decision) => decision.choice === 'ignore');
    const hasReport = saved.some((decision) => decision.choice !== 'ignore');
    const choices = Object.entries(labels).filter(
        ([key]) =>
            (hasDifference || saved.length > 0 || source === 'rqrr') &&
            (key === 'ignore' ? !hasIgnore : !hasReport)
    );
    // Several selected streets get an action only once grouped
    const disabled = groupIds.length > 0 && !isGrouped;
    return (
        <div className="street-difference-actions">
            {groupIds.length > 0 && (
                <p>
                    {groupIds.length + 1}{' '}
                    {source === 'rqrr' ? 'tronçons RQRR sélectionnés' : 'voies OSM sélectionnées'}:{' '}
                    {disabled
                        ? 'choisir « Grouper » au clic droit sur l’un d’eux pour leur appliquer une action.'
                        : 'l’action s’applique à tous.'}
                </p>
            )}
            {saved.map((decision) => (
                <p key={decision.choice}>
                    {labels[decision.choice] ?? CHOICES[source][decision.choice]}
                    {decision.note && ` (${decision.note})`}.{' '}
                    <WaButton
                        size="s"
                        appearance="outlined"
                        disabled={disabled}
                        onClick={() => save(decision, true)}
                    >
                        Annuler
                    </WaButton>
                </p>
            ))}
            {choices.length > 0 && (
                <>
                    <select
                        value={choice}
                        disabled={disabled}
                        onChange={(e) => setChoice(e.target.value as Choice | '')}
                    >
                        <option value="">
                            {hasDifference || source === 'osm'
                                ? 'Que faire de cette différence ?'
                                : 'Signaler ce tronçon ?'}
                        </option>
                        {choices.map(([key, label]) => (
                            <option key={key} value={key}>
                                {label}
                            </option>
                        ))}
                    </select>
                    {choice !== '' && !disabled && (
                        <>
                            {choice !== 'ignore' && (
                                <WaTextarea
                                    className="street-difference-note"
                                    size="s"
                                    rows={2}
                                    resize="vertical"
                                    placeholder="Note, ex. bout de rue érodé par le littoral"
                                    value={note}
                                    onInput={(e) =>
                                        setNote((e.target as HTMLTextAreaElement).value)
                                    }
                                />
                            )}
                            <WaButton
                                size="s"
                                onClick={() => save({ choice, note: note.trim() || null })}
                            >
                                Enregistrer
                            </WaButton>
                        </>
                    )}
                </>
            )}
        </div>
    );
};

export default StreetDifferenceActions;
