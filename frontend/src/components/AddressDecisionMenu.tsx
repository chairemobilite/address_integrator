import React from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaTextarea from '@awesome.me/webawesome/dist/react/textarea/index.js';

import { request } from '../socket.js';

/** Decision on a source address (`AddressAction` in rust/backend/src/db/combined/address_decisions.rs) */
export type AddressAction =
    | 'ignore'
    | 'postpone'
    | 'unit'
    | 'suffix'
    | 'accept_osm'
    | 'keep'
    | 'accept_rqa'
    | 'accept_without_pr'
    | 'accept_out_of_sequence'
    | 'report'
    | 'report_mamh';

/** Source address of a decision (`DecidedAddress` in the api-server) */
export type DecidedAddress =
    | { source: 'pr'; id_provinc: string; numero: number; odonyme: string }
    | { source: 'rqa'; identifiant_unique_adresse: string };

/** Labels of the decisions */
export const ADDRESS_ACTIONS: Record<AddressAction, string> = {
    ignore: 'Ignorer',
    postpone:
        'Reporter (à revalider plus tard : en construction, pas encore dans les données officielles)',
    unit: "Mettre dans l'unité",
    suffix: 'Mettre dans le suffixe',
    accept_osm:
        'Point OSM correct : point à corriger dans le rôle foncier de la Chaire Mobilité (pas celui du MAMH)',
    keep: 'Conservée dans une plage PR (absente du RQA, signalée au RQA)',
    accept_rqa:
        'Point RQA correct : point à corriger dans le rôle foncier de la Chaire Mobilité (pas celui du MAMH)',
    accept_without_pr: 'Accepter et combiner, en ignorant le rôle foncier',
    accept_out_of_sequence: 'Numéro correct malgré ses voisins : combiner',
    report: 'À signaler au RQA (exporté dans les signalements RQA)',
    report_mamh: 'Erreur du rôle foncier à signaler au MAMH (exportée dans les signalements MAMH)',
};

/** Decision saved on a source address: its action, whether it is reported to the RQA or the MAMH, and its reason */
export type SavedDecision = {
    action: AddressAction | null;
    report: boolean;
    report_mamh: boolean;
    reason: string | null;
};

/** Reports kept with the other action of a decision, each one also the key of its flag in `SavedDecision` */
const REPORTS = ['report', 'report_mamh'] as const;

/** Report kept with the other action of a decision (see `REPORTS`) */
type Report = (typeof REPORTS)[number];

/**
 * Saved decision from the properties of an address or the attributes of a source row
 * @param action Saved action, empty or null when none
 * @param report Whether the address is reported (`'true'` in the attributes of a source row)
 * @param reason Reason, empty or null when none
 * @param reportMamh Whether the property registry address is reported to the MAMH
 * @returns The saved decision, undefined when there is none
 */
export const savedDecision = (
    action: string | null | undefined,
    report: boolean | string | undefined,
    reason: string | null | undefined,
    reportMamh = false
): SavedDecision | undefined => {
    const reported = report === true || report === 'true';
    return action || reported || reportMamh
        ? {
              action: (action || null) as AddressAction | null,
              report: reported,
              report_mamh: reportMamh,
              reason: reason || null,
          }
        : undefined;
};

type Props = {
    address: DecidedAddress;
    /** Title of the menu, e.g. « Que faire de cette adresse ? » */
    title: string;
    /** Decisions offered, in this order */
    actions: AddressAction[];
    /** Saved decision, none when undefined */
    saved?: SavedDecision;
    /** OSM id of the OSM address to accept with the `accept_osm` decision */
    acceptedOsmId?: string | null;
    /** Id of the RQA address to accept with the `accept_rqa` decision */
    acceptedRqaId?: string | null;
    /** Other units of the civic number of the address, each one a source address with its own decision: the
     * decision is saved on them too when asked, none by default */
    otherUnits?: DecidedAddress[];
    /** Called with the new saved decision after it is saved, without it after it is cancelled */
    onChange: (saved?: SavedDecision) => void;
    onError: (message: string) => void;
};

/**
 * Menu of the decision on a source address not combined automatically, with an optional reason (see
 * `address_decisions`); a saved decision is shown with its reason to edit and save again, and a button to cancel it. A report is kept with the other
 * action: each one can still be added when the other is saved (see `REPORTS`).
 * @param props.address Source address
 * @param props.title Title of the menu
 * @param props.actions Decisions offered
 * @param props.saved Saved decision
 * @param props.acceptedOsmId OSM id of the OSM address to accept with the `accept_osm` decision
 * @param props.acceptedRqaId Id of the RQA address to accept with the `accept_rqa` decision
 * @param props.otherUnits Other units of the civic number of the address, to save the decision on them too
 * @param props.onChange Called with the new saved decision after the change, none when cancelled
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
    // The OSM id goes with the `accept_osm` decision only
    // The id of the accepted address goes with its decision only
    const osmId = (decided: AddressAction | null) => ({
        ...(decided === 'accept_osm' && { accepted_osm_id: acceptedOsmId }),
        ...(decided === 'accept_rqa' && { accepted_rqa_id: acceptedRqaId }),
    });
    const [action, setAction] = React.useState<AddressAction | ''>('');
    const [reason, setReason] = React.useState('');
    // Reason of the saved decision, edited and saved again with the same decision
    const [note, setNote] = React.useState(saved?.reason ?? '');
    React.useEffect(() => setNote(saved?.reason ?? ''), [saved?.reason]);
    // Whether the decision is saved on the other units of the civic number too
    const [allUnits, setAllUnits] = React.useState(false);
    // A RQA address accepted without property registry address is combined with all the units of its civic number
    const offersAllUnits = otherUnits.length > 0 && action !== 'accept_without_pr';
    // `otherData`: data of the same change on other addresses
    const change = (
        event: string,
        data: unknown,
        newSaved?: SavedDecision,
        otherData: unknown[] = []
    ) =>
        Promise.all([data, ...otherData].map((item) => request(event, item)))
            .then(() => {
                setAction('');
                setReason('');
                setAllUnits(false);
                onChange(newSaved);
            })
            .catch((e: Error) => onError(e.message));

    const isReport = (key: AddressAction): key is Report =>
        (REPORTS as readonly AddressAction[]).includes(key);
    const savedReports = REPORTS.filter((key) => saved?.[key]);
    const savedLabels = [saved?.action, ...savedReports]
        .filter((key): key is AddressAction => !!key)
        .map((key) => ADDRESS_ACTIONS[key]);
    const offered = actions.filter((key) => (isReport(key) ? !saved?.[key] : !saved?.action));
    return (
        <>
            {saved && (
                <div className="address-decision">
                    {savedLabels.join(' ; ')}
                    <WaTextarea
                        size="s"
                        rows={2}
                        resize="vertical"
                        placeholder="Raison (optionnelle)"
                        value={note}
                        onInput={(e) => setNote((e.target as HTMLTextAreaElement).value)}
                    />
                    {note.trim() !== (saved.reason ?? '') && (
                        <WaButton
                            size="s"
                            onClick={() =>
                                change(
                                    'addresses.decide',
                                    {
                                        ...address,
                                        ...osmId(saved.action),
                                        action: saved.action ?? savedReports[0],
                                        reason: note,
                                    },
                                    { ...saved, reason: note.trim() || saved.reason }
                                )
                            }
                        >
                            Enregistrer
                        </WaButton>
                    )}
                    <WaButton
                        size="s"
                        appearance="outlined"
                        onClick={() => change('addresses.undoDecision', address)}
                    >
                        {saved.action ? 'Retirer la décision' : 'Retirer le signalement'}
                    </WaButton>
                </div>
            )}
            {offered.length > 0 && (
                <div className="address-decision">
                    <select
                        value={action}
                        onChange={(e) => setAction(e.target.value as AddressAction | '')}
                    >
                        <option value="">{title}</option>
                        {offered.map((key) => (
                            <option key={key} value={key}>
                                {ADDRESS_ACTIONS[key]}
                            </option>
                        ))}
                    </select>
                    {action !== '' && (
                        <>
                            <WaTextarea
                                size="s"
                                rows={2}
                                resize="vertical"
                                placeholder="Raison (optionnelle)"
                                value={reason}
                                onInput={(e) => setReason((e.target as HTMLTextAreaElement).value)}
                            />
                            {offersAllUnits && (
                                <label>
                                    <input
                                        type="checkbox"
                                        checked={allUnits}
                                        onChange={(e) => setAllUnits(e.target.checked)}
                                    />{' '}
                                    Transposer la décision à toutes les unités de ce numéro civique
                                </label>
                            )}
                            <WaButton
                                size="s"
                                onClick={() =>
                                    change(
                                        'addresses.decide',
                                        { ...address, ...osmId(action), action, reason },
                                        // Same merge as `decide_address`: a report is kept with the other action
                                        {
                                            action: isReport(action)
                                                ? (saved?.action ?? null)
                                                : action,
                                            report: action === 'report' || !!saved?.report,
                                            report_mamh:
                                                action === 'report_mamh' || !!saved?.report_mamh,
                                            reason: reason.trim() || (saved?.reason ?? null),
                                        },
                                        (offersAllUnits && allUnits ? otherUnits : []).map(
                                            (unit) => ({ ...unit, action, reason })
                                        )
                                    )
                                }
                            >
                                Enregistrer
                            </WaButton>
                        </>
                    )}
                </div>
            )}
        </>
    );
};

export default AddressDecisionMenu;
