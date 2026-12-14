import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaTextarea from '@awesome.me/webawesome/dist/react/textarea/index.js';

import { request } from '../socket.js';

/** Correction reported (`Report` in rust/backend/src/db/rqrr/reported_differences.rs) */
type Report = {
    kind:
        | 'removed'
        | 'geometry'
        | 'rqrr_missing_discriminator'
        | 'qo_discriminator'
        | 'odonym'
        | 'other_street'
        | 'missing'
        | 'osm_fix'
        | 'postponed';
    note: string | null;
};

/** Choices of the menu: ignore the difference, or report a correction */
type Choice = 'ignore' | Report['kind'];

/** Saved choice with its note */
type Decision = { choice: Choice; note: string | null };

/** What happened to a decision */
export type DecisionChange = 'saved' | 'cancelled';

/** Key ignoring the difference of the selected street, outside of a text field */
const IGNORE_KEY = 'i';

/** Choices of each source; their labels, also those of the saved state, are the `streetDifferenceActions.choices`
 * translations */
const CHOICES: Record<'rqrr' | 'osm', Choice[]> = {
    rqrr: [
        'ignore',
        'removed',
        'geometry',
        'rqrr_missing_discriminator',
        'qo_discriminator',
        'odonym',
        'other_street',
        'postponed',
    ],
    osm: ['ignore', 'missing', 'osm_fix', 'postponed'],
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
    /** Whether the OSM name lacks the RQRR discriminator, which is to correct in OSM and cannot be ignored */
    missesDiscriminator: boolean;
    /** Called after the difference is ignored or reported (`saved`), or no longer (`cancelled`), to compare
     * again */
    onChange: (change: DecisionChange) => void;
    onError: (message: string) => void;
};

/**
 * Menu of what to do with the difference of a RQRR road segment or OSM street with the other source:
 * ignore it (see `ignored_differences`), e.g. a RQRR segment going on past the end of the OSM street on a
 * service track, or report a correction with a note (see `reported_differences`): to the ministry, a RQRR
 * segment that no longer exists (e.g. eroded by the shore) or whose geometry is wrong, or an OSM street
 * missing from the RQRR; or an OSM street to correct in OSM, to share the edits between people or over
 * time; or a difference to check again later (postponed), e.g. a street proposed or under construction. Ignoring is a button, also done by the `IGNORE_KEY` key; the reports are in a list, with a note saved
 * by its button or by Ctrl+Enter (Cmd+Enter) in the note. A difference can be both ignored and reported, e.g.
 * a geometry difference accepted and a discriminator to correct; each saved decision is shown with a button to
 * cancel it, and a report with a button to change its kind or its note.
 * @param props.source Source of the street
 * @param props.id Id of the RQRR road segment or of the OSM street
 * @param props.groupIds Ids of the streets selected with this one
 * @param props.isGrouped Whether the selected streets are a group, which get the same decisions
 * @param props.hasDifference Whether the street differs from the other source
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
    missesDiscriminator,
    onChange,
    onError,
}: Props): React.JSX.Element | null => {
    const { t } = useTranslation();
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
                onChange(cancel ? 'cancelled' : 'saved');
            })
            .catch((e: Error) => onError(e.message));
    };

    // Label of each choice. Any difference can be ignored, by its geometry or by the name of the street of the
    // other source it lies along (e.g. a highway and its ramps not split at the same place in RQRR and OSM),
    // except a missing discriminator
    const labels: Partial<Record<Choice, string>> = Object.fromEntries(
        CHOICES[source].map((key) => [key, t(`streetDifferenceActions.choices.${key}`)])
    );
    if (!hasDifference || missesDiscriminator) {
        delete labels.ignore;
    }

    // Several selected streets get an action only once grouped
    const disabled = groupIds.length > 0 && !isGrouped;
    const canIgnore =
        labels.ignore !== undefined &&
        saved !== undefined &&
        !saved.some((decision) => decision.choice === 'ignore');
    const saveReport = () => choice !== '' && save({ choice, note: note.trim() || null });

    // The note is typed right after its kind of report is chosen
    const noteElement = React.useRef<React.ComponentRef<typeof WaTextarea>>(null);
    React.useEffect(() => {
        const element = noteElement.current;
        if (choice === '' || !element) {
            return;
        }
        // The field of the Web Awesome element is rendered after it: focusing it before throws
        Promise.resolve(element.updateComplete).then(() => {
            if (element.isConnected) {
                element.focus();
            }
        });
    }, [choice]);

    const ignoresByKey = canIgnore && !disabled;
    React.useEffect(() => {
        if (!ignoresByKey) {
            return;
        }
        const ignoreByKey = (event: KeyboardEvent) => {
            const isTyping =
                event.target instanceof HTMLElement &&
                event.target.closest('input, textarea, select, wa-textarea, wa-input') !== null;
            if (
                event.key.toLowerCase() === IGNORE_KEY &&
                !isTyping &&
                !event.ctrlKey &&
                !event.metaKey &&
                !event.altKey
            ) {
                save({ choice: 'ignore', note: null });
            }
        };
        document.addEventListener('keydown', ignoreByKey);
        return () => document.removeEventListener('keydown', ignoreByKey);
    }, [ignoresByKey, source, id, groupIds]);

    if (saved === undefined) {
        return null;
    }
    // Only the kind of decision not saved yet can be added: ignoring the difference or a report; the saved
    // report can be replaced by choosing a kind again
    const report = saved.find((decision) => decision.choice !== 'ignore');
    const reportChoices = Object.entries(labels).filter(
        ([key]) =>
            key !== 'ignore' &&
            (hasDifference || saved.length > 0 || source === 'rqrr') &&
            (report === undefined || choice !== '')
    );
    return (
        <div className="street-difference-actions">
            {groupIds.length > 0 && (
                <p>
                    {t(`streetDifferenceActions.selected.${source}`, {
                        count: groupIds.length + 1,
                    })}{' '}
                    {disabled
                        ? t('streetDifferenceActions.groupFirst')
                        : t('streetDifferenceActions.appliesToAll')}
                </p>
            )}
            {saved.map((decision) => (
                <p key={decision.choice}>
                    {labels[decision.choice] ??
                        t(`streetDifferenceActions.choices.${decision.choice}`)}
                    {decision.note && ` (${decision.note})`}.{' '}
                    {decision.choice !== 'ignore' && choice === '' && (
                        <WaButton
                            size="s"
                            appearance="outlined"
                            disabled={disabled}
                            onClick={() => {
                                setChoice(decision.choice);
                                setNote(decision.note ?? '');
                            }}
                        >
                            {t('common.edit')}
                        </WaButton>
                    )}{' '}
                    <WaButton
                        size="s"
                        appearance="outlined"
                        disabled={disabled}
                        onClick={() => save(decision, true)}
                    >
                        {t('common.cancel')}
                    </WaButton>
                </p>
            ))}
            {canIgnore && (
                <WaButton
                    size="s"
                    variant="brand"
                    disabled={disabled}
                    onClick={() => save({ choice: 'ignore', note: null })}
                >
                    {t('streetDifferenceActions.ignore', { key: IGNORE_KEY.toUpperCase() })}
                </WaButton>
            )}
            {reportChoices.length > 0 && (
                <>
                    <select
                        value={choice}
                        disabled={disabled}
                        onChange={(e) => setChoice(e.target.value as Choice | '')}
                    >
                        <option value="">{t('streetDifferenceActions.report')}</option>
                        {reportChoices.map(([key, label]) => (
                            <option key={key} value={key}>
                                {label}
                            </option>
                        ))}
                    </select>
                    {choice !== '' && !disabled && (
                        <>
                            <WaTextarea
                                ref={noteElement}
                                className="street-difference-note"
                                size="s"
                                rows={2}
                                resize="vertical"
                                placeholder={t('reportToMinistry.note')}
                                value={note}
                                onInput={(e) => setNote((e.target as HTMLTextAreaElement).value)}
                                onKeyDown={(e) => {
                                    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
                                        saveReport();
                                    }
                                }}
                            />
                            <WaButton size="s" onClick={saveReport}>
                                {t('common.save')}
                            </WaButton>
                        </>
                    )}
                </>
            )}
        </div>
    );
};

export default StreetDifferenceActions;
