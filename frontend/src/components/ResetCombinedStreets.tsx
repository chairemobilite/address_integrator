import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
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
    const { t } = useTranslation();
    // What the reset would delete while its confirmation dialog is open, and the reset result
    const [resetCounts, setResetCounts] = React.useState<ResetCounts>();
    const [resetMessage, setResetMessage] = React.useState<string>();

    const askReset = () =>
        request<ResetCounts>('combinedStreets.resetCounts', municipalityCode)
            .then(setResetCounts)
            .catch((e: Error) => onError(e.message));
    const reset = () => {
        setResetCounts(undefined);
        setResetMessage(t('resetCombinedStreets.resetting'));
        request<number>('combinedStreets.reset', municipalityCode)
            .then((deleted) => {
                setResetMessage(t('resetCombinedStreets.deleted', { count: deleted }));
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
                {t('resetCombinedStreets.button')}
            </WaButton>
            {resetMessage && <p>{resetMessage}</p>}
            <WaDialog
                label={t('resetCombinedStreets.label', { municipality: municipalityName })}
                open={resetCounts !== undefined}
                onWaAfterHide={() => setResetCounts(undefined)}
            >
                {resetCounts && <p>{t('resetCombinedStreets.confirm', resetCounts)}</p>}
                <WaButton slot="footer" size="s" variant="danger" onClick={reset}>
                    {t('common.delete')}
                </WaButton>
                <WaButton
                    slot="footer"
                    size="s"
                    appearance="plain"
                    onClick={() => setResetCounts(undefined)}
                >
                    {t('common.cancel')}
                </WaButton>
            </WaDialog>
        </>
    );
};

export default ResetCombinedStreets;
