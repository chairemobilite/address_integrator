import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';
import WaTextarea from '@awesome.me/webawesome/dist/react/textarea/index.js';

import { request } from '../socket.js';

/** Odonymie Québec odonym to report, with the RQRR names that have the discriminator it lacks */
export type QoMissingDiscriminator = { odonym: string; rqrrNames: string[] };

type Props = {
    municipalityCode: number;
    /** Odonym being reported, the dialog is closed when undefined */
    reporting: QoMissingDiscriminator | undefined;
    onSaved: () => void;
    onClose: () => void;
    onError: (message: string) => void;
};

/**
 * Dialog reporting to the Commission de toponymie an Odonymie Québec odonym missing the discriminator of
 * the RQRR streets of this name, with a note (see rust/backend/src/db/quebec_odonyms/reported_differences.rs)
 * @param props.municipalityCode Municipality of the odonym
 * @param props.reporting Odonym being reported
 * @param props.onSaved Called after the report is saved
 * @param props.onClose Called when the dialog is closed
 * @param props.onError Called with the server error message
 */
const QoReportDialog = ({
    municipalityCode,
    reporting,
    onSaved,
    onClose,
    onError,
}: Props): JSX.Element => {
    const [note, setNote] = React.useState('');

    const save = () => {
        if (!reporting) {
            return;
        }
        request<null>('quebecOdonyms.setReport', {
            municipalityCode,
            odonym: reporting.odonym,
            report: {
                odonym: reporting.odonym,
                kind: 'missing_discriminator',
                rqrrNames: reporting.rqrrNames,
                note: note.trim() || null,
            },
        })
            .then(() => {
                setNote('');
                onSaved();
            })
            .catch((e: Error) => onError(e.message));
    };

    return (
        <WaDialog
            label="Signaler à Odonymie Québec"
            open={reporting !== undefined}
            onWaAfterHide={onClose}
        >
            {reporting && (
                <p>
                    « {reporting.odonym} » n’a pas le discriminant du RQRR :{' '}
                    {reporting.rqrrNames.join(', ')}.
                </p>
            )}
            <WaTextarea
                size="s"
                rows={2}
                resize="vertical"
                placeholder="Note"
                value={note}
                onInput={(e) => setNote((e.target as HTMLTextAreaElement).value)}
            />
            <WaButton slot="footer" size="s" onClick={save}>
                Enregistrer
            </WaButton>
            <WaButton slot="footer" size="s" appearance="plain" onClick={onClose}>
                Annuler
            </WaButton>
        </WaDialog>
    );
};

export default QoReportDialog;
