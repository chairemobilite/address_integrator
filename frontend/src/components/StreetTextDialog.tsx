import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDialog from '@awesome.me/webawesome/dist/react/dialog/index.js';
import WaInput from '@awesome.me/webawesome/dist/react/input/index.js';

import type { ListedStreet } from './StreetList.js';

type Props = {
    /** Street of the action, the dialog is closed when undefined */
    street: ListedStreet | undefined;
    title: string;
    /** What the action does, shown above the field */
    description: string;
    /** Label of the field */
    label: string;
    /** Text of the field when the dialog opens, empty by default */
    initialText?: string;
    /** Called with the entered text, without surrounding spaces. The parent closes the dialog once it is saved; when
     * the promise is rejected, its error is shown and the dialog stays open to correct the text. */
    onSave: (text: string) => Promise<unknown>;
    onClose: () => void;
};

/**
 * Dialog asking the text needed by an action on a street, e.g. its corrected name. An empty or unchanged text cannot
 * be saved. The server error is shown in the dialog: the left panel, which shows the other errors, is behind it.
 * @param props.street Street of the action
 * @param props.title Title of the dialog
 * @param props.description What the action does
 * @param props.label Label of the field
 * @param props.initialText Text of the field when the dialog opens
 * @param props.onSave Called with the entered text
 * @param props.onClose Called when the dialog is closed
 */
const StreetTextDialog = ({
    street,
    title,
    description,
    label,
    initialText = '',
    onSave,
    onClose,
}: Props): JSX.Element => {
    const { t } = useTranslation();
    const [text, setText] = React.useState(initialText);
    const [isSaving, setIsSaving] = React.useState(false);
    const [error, setError] = React.useState<string>();
    // The text and the error of a street are not kept for the next one
    React.useEffect(() => {
        setText(initialText);
        setError(undefined);
    }, [street]);

    const entered = text.trim();
    const save = () => {
        setIsSaving(true);
        setError(undefined);
        onSave(entered)
            .catch((e: Error) => setError(e.message))
            .finally(() => setIsSaving(false));
    };

    return (
        <WaDialog label={title} open={street !== undefined} onWaAfterHide={onClose}>
            {street && (
                <p>
                    <strong>{street.name}</strong>
                </p>
            )}
            <p>{description}</p>
            <WaInput
                size="s"
                label={label}
                value={text}
                onInput={(e) => setText((e.target as HTMLInputElement).value)}
            />
            {error && <p className="error">{error}</p>}
            <WaButton
                slot="footer"
                size="s"
                loading={isSaving}
                disabled={isSaving || entered === '' || entered === initialText}
                onClick={save}
            >
                {t('common.save')}
            </WaButton>
            <WaButton slot="footer" size="s" appearance="plain" onClick={onClose}>
                {t('common.cancel')}
            </WaButton>
        </WaDialog>
    );
};

export default StreetTextDialog;
