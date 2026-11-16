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
    | 'accept_osm_but_update_pr'
    | 'keep'
    | 'accept_rqa'
    | 'accept_without_pr'
    | 'accept_out_of_sequence'
    | 'report'
    | 'report_mamh'
    | 'force_osm';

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
    accept_osm_but_update_pr:
        'Point OSM correct : point à corriger dans le rôle foncier de la Chaire Mobilité (pas celui du MAMH)',
    keep: 'Conserver et combiner (absente du RQA, signalée au RQA)',
    accept_rqa:
        'Point RQA correct : point à corriger dans le rôle foncier de la Chaire Mobilité (pas celui du MAMH)',
    accept_without_pr: 'Accepter et combiner, en ignorant le rôle foncier',
    accept_out_of_sequence: 'Numéro correct malgré ses voisins : combiner',
    report: 'À signaler au RQA (exporté dans les signalements RQA)',
    report_mamh: 'Erreur du rôle foncier à signaler au MAMH (exportée dans les signalements MAMH)',
    force_osm:
        'OSM correct tel quel : accepté malgré ses différences (à revalider si l’adresse OSM change)',
};

/** Decision saved on a source address: its action, whether it is reported to the RQA or the MAMH, whether its OSM
 * address is accepted as it is, and its reason */
export type SavedDecision = {
    action: AddressAction | null;
    report: boolean;
    report_mamh: boolean;
    force_osm: boolean;
    reason: string | null;
};

/** Decisions kept with the other action of a decision (the reports, and the OSM address accepted as it is), each one
 * also the key of its flag in `SavedDecision` */
const FLAGS = ['report', 'report_mamh', 'force_osm'] as const;

/** Decision kept with the other action of a decision (see `FLAGS`) */
type Flag = (typeof FLAGS)[number];

/**
 * Saved decision from the properties of an address or the attributes of a source row
 * @param action Saved action, empty or null when none
 * @param report Whether the address is reported (`'true'` in the attributes of a source row)
 * @param reason Reason, empty or null when none
 * @param reportMamh Whether the property registry address is reported to the MAMH
 * @param forceOsm Whether the OSM address of the address is accepted as it is
 * @returns The saved decision, undefined when there is none
 */
export const savedDecision = (
    action: string | null | undefined,
    report: boolean | string | undefined,
    reason: string | null | undefined,
    reportMamh = false,
    forceOsm = false
): SavedDecision | undefined => {
    const reported = report === true || report === 'true';
    return action || reported || reportMamh || forceOsm
        ? {
              action: (action || null) as AddressAction | null,
              report: reported,
              report_mamh: reportMamh,
              force_osm: forceOsm,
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
    /** OSM id of the OSM address to accept with the `accept_osm_but_update_pr` and `force_osm` decisions */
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
 * Menu of the decision on a source address not combined automatically, saved as soon as it is selected (see
 * `address_decisions`). The menu stays, with the saved decision selected: another one replaces it, and the first
 * choice, without decision, cancels it (the address is to validate again). A report or an OSM address accepted as
 * it is is kept with the other action (see `FLAGS`): both are then listed above the menu, and cancelled together.
 * An OSM address accepted as it is alone is cancelled apart: the other decision of the address, taken in another
 * menu, is kept. The optional reason of a saved decision is edited under the menu and saved with its button.
 * @param props.address Source address
 * @param props.title Title of the menu
 * @param props.actions Decisions offered
 * @param props.saved Saved decision
 * @param props.acceptedOsmId OSM id of the OSM address to accept with the `accept_osm_but_update_pr` and `force_osm`
 * decisions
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
    // The id of the accepted address goes with its decision only
    const acceptedId = (decided: AddressAction | null) => ({
        ...((decided === 'accept_osm_but_update_pr' || decided === 'force_osm') && {
            accepted_osm_id: acceptedOsmId,
        }),
        ...(decided === 'accept_rqa' && { accepted_rqa_id: acceptedRqaId }),
    });
    // Reason of the saved decision, edited and saved again with the same decision
    const [note, setNote] = React.useState(saved?.reason ?? '');
    React.useEffect(() => setNote(saved?.reason ?? ''), [saved?.reason]);
    // Whether the next decision is saved on the other units of the civic number too
    const [allUnits, setAllUnits] = React.useState(false);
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

    const isFlag = (key: AddressAction): key is Flag =>
        (FLAGS as readonly AddressAction[]).includes(key);
    const savedFlags = FLAGS.filter((key) => saved?.[key]);
    const savedLabels = [saved?.action, ...savedFlags]
        .filter((key): key is AddressAction => !!key)
        .map((key) => ADDRESS_ACTIONS[key]);
    // The saved decision selected in the menu: its action, else its first flag
    const selected = saved?.action ?? savedFlags[0] ?? '';
    const select = (action: AddressAction | '') => {
        if (action === '') {
            return change(
                selected === 'force_osm' ? 'addresses.unforceOsm' : 'addresses.undoDecision',
                address
            );
        }
        const reason = saved?.reason ?? '';
        // A RQA address accepted without property registry address is combined with all the units of its civic
        // number: the decision is not saved on them
        const units = allUnits && action !== 'accept_without_pr' ? otherUnits : [];
        return change(
            'addresses.decide',
            { ...address, ...acceptedId(action), action, reason },
            // Same merge as `decide_address`: a flag is kept with the other action
            {
                action: isFlag(action) ? (saved?.action ?? null) : action,
                report: action === 'report' || !!saved?.report,
                report_mamh: action === 'report_mamh' || !!saved?.report_mamh,
                force_osm: action === 'force_osm' || !!saved?.force_osm,
                reason: saved?.reason ?? null,
            },
            units.map((unit) => ({ ...unit, action, reason }))
        );
    };
    return (
        <div className="address-decision">
            {/* An action and a flag, or two flags: the menu shows one only */}
            {savedLabels.length > 1 && savedLabels.join(' ; ')}
            {otherUnits.length > 0 && (
                <label>
                    <input
                        type="checkbox"
                        checked={allUnits}
                        onChange={(e) => setAllUnits(e.target.checked)}
                    />{' '}
                    Transposer la prochaine décision à toutes les unités de ce numéro civique
                </label>
            )}
            <select value={selected} onChange={(e) => select(e.target.value as AddressAction | '')}>
                <option value="">{saved ? `${title} (annuler la décision)` : title}</option>
                {actions.map((key) => (
                    <option key={key} value={key}>
                        {ADDRESS_ACTIONS[key]}
                    </option>
                ))}
            </select>
            {saved && (
                <>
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
                                        ...acceptedId(selected || null),
                                        action: selected,
                                        reason: note,
                                    },
                                    { ...saved, reason: note.trim() || saved.reason }
                                )
                            }
                        >
                            Enregistrer la raison
                        </WaButton>
                    )}
                </>
            )}
        </div>
    );
};

export default AddressDecisionMenu;
