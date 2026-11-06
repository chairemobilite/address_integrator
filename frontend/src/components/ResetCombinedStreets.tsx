import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';

import { request } from '../socket.js';

/** Rows deleted by `combinedStreets.reset` (rust/backend/src/db/combined/reset.rs) */
type ResetCounts = { streets: number; validations: number; addresses: number };

type Props = {
    municipalityCode: number;
    municipalityName: string;
    disabled: boolean;
    /** Called after the deletion, to empty and load the streets again */
    onReset: () => unknown;
    onError: (message: string) => void;
};

/**
 * Button deleting all the combined streets of the municipality, with their validations and changes, after
 * a confirmation dialog giving what will be deleted (to redo the validation, e.g. for tests), and the
 * result of the deletion
 * @param props.municipalityCode Code of the municipality
 * @param props.municipalityName Name of the municipality, in the dialog title
 * @param props.disabled Disables the button, e.g. while the validation runs
 * @param props.onReset Called after the deletion
 * @param props.onError Called with the server error message
 */
const ResetCombinedStreets = ({
    municipalityCode,
    municipalityName,
    disabled,
    onReset,
    onError,
}: Props): JSX.Element => {
    // What the reset would delete while its confirmation dialog is open, and the reset result
    const [resetCounts, setResetCounts] = React.useState<ResetCounts>();
    const [resetMessage, setResetMessage] = React.useState<string>();

    const askReset = () =>
        request<ResetCounts>('combinedStreets.resetCounts', municipalityCode)
            .then(setResetCounts)
            .catch((e: Error) => onError(e.message));
    const reset = () => {
        setResetCounts(undefined);
        setResetMessage('Réinitialisation…');
        request<number>('combinedStreets.reset', municipalityCode)
            .then((deleted) => {
                setResetMessage(`${deleted} rues combinées supprimées`);
                return onReset();
            })
            .catch((e: Error) => {
                setResetMessage(undefined);
                onError(e.message);
            });
    };

    return (
        <>
            <WaButton size="s" variant="danger" disabled={disabled} onClick={askReset}>
                Réinitialiser les noms de rue et les changements
            </WaButton>
            {resetMessage && <p>{resetMessage}</p>}
            <WaDialog
                label={`Réinitialiser ${municipalityName} ?`}
                open={resetCounts !== undefined}
                onWaAfterHide={() => setResetCounts(undefined)}
            >
                {resetCounts && (
                    <p>
                        {resetCounts.streets} rues combinées, {resetCounts.validations} validations
                        (CLI comprises) et {resetCounts.addresses} adresses combinées seront
                        supprimées, ainsi que les scissions, discriminants ajoutés et liens
                        d’adresses. Cette action est irréversible.
                    </p>
                )}
                <WaButton slot="footer" size="s" variant="danger" onClick={reset}>
                    Supprimer
                </WaButton>
                <WaButton
                    slot="footer"
                    size="s"
                    appearance="plain"
                    onClick={() => setResetCounts(undefined)}
                >
                    Annuler
                </WaButton>
            </WaDialog>
        </>
    );
};

export default ResetCombinedStreets;
