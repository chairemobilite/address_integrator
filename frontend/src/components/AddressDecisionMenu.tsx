import React from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaTextarea from '@awesome.me/webawesome/dist/react/textarea/index.js';

import { request } from '../socket.js';

/** Decision on a source address (`AddressAction` in rust/backend/src/db/combined/address_decisions.rs) */
export type AddressAction =
    | 'ignore'
    | 'postpone'
    | 'unit'
    | 'suffix'
    | 'accept_osm_but_update_pr'
    | 'keep'
    | 'accept_rqa'
    | 'accept_rqa_street'
    | 'accept_without_pr'
    | 'accept_out_of_sequence'
    | 'report'
    | 'report_mamh'
    | 'force_osm';

/** Source address of a decision (`DecidedAddress` in the api-server) */
export type DecidedAddress =
    | { source: 'pr'; id_provinc: string; numero: number; odonyme: string }
    | { source: 'rqa'; identifiant_unique_adresse: string };

/** Decision saved on a source address: its action with its reason, whether it is reported to the RQA or the MAMH
 * with the reason of each report, and whether its OSM address is accepted as it is, with its reason */
export type SavedDecision = {
    action: AddressAction | null;
    report: boolean;
    report_mamh: boolean;
    force_osm: boolean;
    /** Reason of the action */
    reason: string | null;
    /** Reason of the report to the RQA */
    report_reason: string | null;
    /** Reason of the report to the MAMH */
    report_mamh_reason: string | null;
    /** Reason of the OSM address accepted as it is */
    force_osm_reason: string | null;
};

/** Decisions kept with the action of a decision (the reports, and the OSM address accepted as it is), each one
 * also the key of its flag in `SavedDecision`: checked apart from the action, and cancelled alone */
const FLAGS = ['report', 'report_mamh', 'force_osm'] as const;

/** Decision kept with the action of a decision (see `FLAGS`) */
type Flag = (typeof FLAGS)[number];

/** Key in `SavedDecision` of the reason of each report */
const REPORT_REASONS = { report: 'report_reason', report_mamh: 'report_mamh_reason' } as const;

/** Report with its own reason (see `REPORT_REASONS`) */
type Report = keyof typeof REPORT_REASONS;

/** Most frequent reasons of a report, suggested while typing: the address is no longer there (e.g. its building
 * was demolished), or never was. In French, as the reports to the RQA and the MAMH, whatever the language of the
 * interface. */
const SUGGESTED_REPORT_REASONS = ["N'existe plus", "N'existe pas"];

/**
 * Saved decision from the properties of an address or the attributes of a source row
 * @param action Saved action, empty or null when none
 * @param report Whether the address is reported (`'true'` in the attributes of a source row)
 * @param reason Reason of the action, empty or null when none
 * @param reportMamh Whether the property registry address is reported to the MAMH
 * @param forceOsm Whether the OSM address of the address is accepted as it is
 * @param flagReasons Reason of the report to the RQA (`report`), to the MAMH (`report_mamh`) and of the OSM address
 * accepted as it is (`force_osm`), none by default
 * @returns The saved decision, undefined when there is none
 */
export const savedDecision = (
    action: string | null | undefined,
    report: boolean | string | undefined,
    reason: string | null | undefined,
    reportMamh = false,
    forceOsm = false,
    flagReasons: { [flag in Flag]?: string | null } = {}
): SavedDecision | undefined => {
    const reported = report === true || report === 'true';
    return action || reported || reportMamh || forceOsm
        ? {
              action: (action || null) as AddressAction | null,
              report: reported,
              report_mamh: reportMamh,
              force_osm: forceOsm,
              reason: reason || null,
              report_reason: flagReasons.report || null,
              report_mamh_reason: flagReasons.report_mamh || null,
              force_osm_reason: flagReasons.force_osm || null,
          }
        : undefined;
};

type Props = {
    address: DecidedAddress;
    /** Title of the menu, e.g. « Que faire de cette adresse ? » */
    title: string;
    /** Decisions offered, in this order: the actions in the menu, the reports and the OSM address accepted as it is
     * as checkboxes */
    actions: AddressAction[];
    /** Saved decision, none when undefined */
    saved?: SavedDecision;
    /** OSM id of the OSM address to accept with the `accept_osm_but_update_pr` and `force_osm` decisions */
    acceptedOsmId?: string | null;
    /** Id of the RQA address to accept with the `accept_rqa` and `accept_rqa_street` decisions */
    acceptedRqaId?: string | null;
    /** Other units of the civic number of the address, each one a source address with its own decision: the
     * decision is saved on them too when asked, none by default */
    otherUnits?: DecidedAddress[];
    /** Called with the new saved decision after it is saved, without it after it is cancelled */
    onChange: (saved?: SavedDecision) => void;
    onError: (message: string) => void;
};

/**
 * Decision on a source address not combined automatically, saved as soon as it is selected (see
 * `address_decisions`). The actions, which replace each other, are in a menu: the saved one is selected, and the
 * first choice, without action, cancels it (the address is to validate again). The reports (to the RQA, to the MAMH)
 * and the OSM address accepted as it is are kept with the action (see `FLAGS`): each one is a checkbox under the
 * menu, checked and unchecked alone. A report kept with the `keep` action, which reports the address to the RQA,
 * cannot be unchecked. The optional reason of the action is edited under the menu (the one of the OSM address
 * accepted as it is when no action of the menu is saved), the one of each report under its checkbox (with the most
 * frequent ones suggested), and saved with its button. The reason of an action is not kept for the action replacing
 * it.
 * @param props.address Source address
 * @param props.title Title of the menu
 * @param props.actions Decisions offered
 * @param props.saved Saved decision
 * @param props.acceptedOsmId OSM id of the OSM address to accept with the `accept_osm_but_update_pr` and `force_osm`
 * decisions
 * @param props.acceptedRqaId Id of the RQA address to accept with the `accept_rqa` and `accept_rqa_street` decisions
 * @param props.otherUnits Other units of the civic number of the address, to save the decision on them too
 * @param props.onChange Called with the new saved decision after the change, none when nothing is left
 * @param props.onError Called with the server error message
 */
const AddressDecisionMenu = ({
    address,
    title,
    actions,
    saved,
    acceptedOsmId,
    acceptedRqaId,
    otherUnits = [],
    onChange,
    onError,
}: Props): React.JSX.Element => {
    const { t } = useTranslation();
    // Labels of the decisions
    const actionLabel = (action: AddressAction) => t(`addressDecisionMenu.actions.${action}`);
    const suggestionsId = React.useId();
    // The id of the accepted address goes with its decision only
    const acceptedId = (decided: AddressAction | null) => ({
        ...((decided === 'accept_osm_but_update_pr' || decided === 'force_osm') && {
            accepted_osm_id: acceptedOsmId,
        }),
        ...((decided === 'accept_rqa' || decided === 'accept_rqa_street') && {
            accepted_rqa_id: acceptedRqaId,
        }),
    });
    const isFlag = (key: AddressAction): key is Flag =>
        (FLAGS as readonly AddressAction[]).includes(key);
    const menuActions: AddressAction[] = actions.filter((key) => !isFlag(key));
    const flags = actions.filter(isFlag);
    // The saved action when it is one of this menu: the one of another menu of the address is not shown here
    const selected = saved?.action && menuActions.includes(saved.action) ? saved.action : '';
    // The action whose reason is edited under the menu: the selected one, else the OSM address accepted as it is
    const noteAction =
        selected || (saved?.force_osm && flags.includes('force_osm') ? 'force_osm' : '');
    const noteKey = noteAction === 'force_osm' ? 'force_osm_reason' : 'reason';
    const savedNote = saved?.[noteKey] ?? '';
    // Reasons being edited: of the action or the OSM address accepted as it is, and of each report
    const [note, setNote] = React.useState(savedNote);
    React.useEffect(() => setNote(savedNote), [savedNote]);
    const [reportNotes, setReportNotes] = React.useState<Record<Report, string>>({
        report: saved?.report_reason ?? '',
        report_mamh: saved?.report_mamh_reason ?? '',
    });
    React.useEffect(
        () =>
            setReportNotes({
                report: saved?.report_reason ?? '',
                report_mamh: saved?.report_mamh_reason ?? '',
            }),
        [saved?.report_reason, saved?.report_mamh_reason]
    );
    // Whether the next decision is saved on the other units of the civic number too
    const [allUnits, setAllUnits] = React.useState(false);
    // The decision once changed, none when it has neither an action nor a flag left
    const changed = (change: Partial<SavedDecision>): SavedDecision | undefined => {
        const decision: SavedDecision = {
            action: null,
            report: false,
            report_mamh: false,
            force_osm: false,
            reason: null,
            report_reason: null,
            report_mamh_reason: null,
            force_osm_reason: null,
            ...saved,
            ...change,
        };
        return decision.action || FLAGS.some((flag) => decision[flag]) ? decision : undefined;
    };
    // `otherData`: data of the same change on other addresses
    const change = (
        event: string,
        data: unknown,
        newSaved?: SavedDecision,
        otherData: unknown[] = []
    ) =>
        Promise.all([data, ...otherData].map((item) => request(event, item)))
            .then(() => {
                setAllUnits(false);
                onChange(newSaved);
            })
            .catch((e: Error) => onError(e.message));

    const select = (action: AddressAction | '') => {
        if (action === '') {
            // The action is cancelled alone: a report or an OSM address accepted as it is, known or not by this
            // menu (the saved decision of another menu of the address), is kept
            return change('addresses.undoAction', address, changed({ action: null, reason: null }));
        }
        // The reason of the previous action is not the one of this action
        const reason = '';
        // A RQA address accepted without property registry address is combined with all the units of its civic
        // number: the decision is not saved on them
        const units = allUnits && action !== 'accept_without_pr' ? otherUnits : [];
        return change(
            'addresses.decide',
            { ...address, ...acceptedId(action), action, reason },
            // A kept address is reported to the RQA
            changed({ action, reason: null, ...(action === 'keep' && { report: true }) }),
            units.map((unit) => ({ ...unit, action, reason }))
        );
    };
    const check = (flag: Flag, checked: boolean) => {
        if (checked) {
            return change(
                'addresses.decide',
                { ...address, ...acceptedId(flag), action: flag, reason: '' },
                changed({ [flag]: true }),
                (allUnits ? otherUnits : []).map((unit) => ({ ...unit, action: flag, reason: '' }))
            );
        }
        return flag === 'force_osm'
            ? change(
                  'addresses.unforceOsm',
                  address,
                  changed({ force_osm: false, force_osm_reason: null })
              )
            : change(
                  'addresses.undoReport',
                  { ...address, report: flag },
                  changed({ [flag]: false, [REPORT_REASONS[flag]]: null })
              );
    };
    return (
        <div className="address-decision">
            {otherUnits.length > 0 && (
                <label>
                    <input
                        type="checkbox"
                        checked={allUnits}
                        onChange={(e) => setAllUnits(e.target.checked)}
                    />{' '}
                    {t('addressDecisionMenu.allUnits')}
                </label>
            )}
            {menuActions.length > 0 ? (
                <select
                    value={selected}
                    onChange={(e) => select(e.target.value as AddressAction | '')}
                >
                    <option value="">
                        {selected ? t('addressDecisionMenu.cancelDecision', { title }) : title}
                    </option>
                    {menuActions.map((key) => (
                        <option key={key} value={key}>
                            {actionLabel(key)}
                        </option>
                    ))}
                </select>
            ) : (
                <span className="address-decision-title">{title}</span>
            )}
            {noteAction && (
                <>
                    <WaTextarea
                        size="s"
                        rows={2}
                        resize="vertical"
                        placeholder={t('addressDecisionMenu.reason')}
                        value={note}
                        onInput={(e) => setNote((e.target as HTMLTextAreaElement).value)}
                    />
                    {note.trim() !== savedNote && (
                        <WaButton
                            size="s"
                            onClick={() =>
                                change(
                                    'addresses.decide',
                                    {
                                        ...address,
                                        ...acceptedId(noteAction),
                                        action: noteAction,
                                        reason: note,
                                    },
                                    changed({ [noteKey]: note.trim() || savedNote || null })
                                )
                            }
                        >
                            {t('addressDecisionMenu.saveReason')}
                        </WaButton>
                    )}
                </>
            )}
            {flags.map((flag) => {
                const reasonKey = flag === 'force_osm' ? undefined : REPORT_REASONS[flag];
                const savedReason = (reasonKey && saved?.[reasonKey]) ?? '';
                return (
                    <React.Fragment key={flag}>
                        <label>
                            <input
                                type="checkbox"
                                checked={!!saved?.[flag]}
                                // A kept address is reported to the RQA
                                disabled={flag === 'report' && saved?.action === 'keep'}
                                onChange={(e) => check(flag, e.target.checked)}
                            />{' '}
                            {actionLabel(flag)}
                        </label>
                        {flag !== 'force_osm' && saved?.[flag] && (
                            <>
                                <input
                                    type="text"
                                    className="address-report-reason"
                                    list={suggestionsId}
                                    placeholder={t('addressDecisionMenu.reportReason')}
                                    aria-label={t('addressDecisionMenu.reasonOf', {
                                        action: actionLabel(flag),
                                    })}
                                    value={reportNotes[flag]}
                                    onChange={(e) =>
                                        setReportNotes({ ...reportNotes, [flag]: e.target.value })
                                    }
                                />
                                {reportNotes[flag].trim() !== savedReason && (
                                    <WaButton
                                        size="s"
                                        onClick={() =>
                                            change(
                                                'addresses.decide',
                                                {
                                                    ...address,
                                                    action: flag,
                                                    reason: reportNotes[flag],
                                                },
                                                changed({
                                                    [REPORT_REASONS[flag]]:
                                                        reportNotes[flag].trim() ||
                                                        savedReason ||
                                                        null,
                                                })
                                            )
                                        }
                                    >
                                        {t('addressDecisionMenu.saveReason')}
                                    </WaButton>
                                )}
                            </>
                        )}
                    </React.Fragment>
                );
            })}
            <datalist id={suggestionsId}>
                {SUGGESTED_REPORT_REASONS.map((reason) => (
                    <option key={reason} value={reason} />
                ))}
            </datalist>
        </div>
    );
};

export default AddressDecisionMenu;
