import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';

import { request } from '../socket.js';
import type { StreetLanguage } from './combinedStreetModels.js';

/** Street languages, whose labels are the `streetLanguageSelect.languages` translations */
const LANGUAGES: readonly StreetLanguage[] = ['fr', 'en'];

/**
 * Language of a combined street name, editable: the order of its parts when the name is rebuilt (French: generic,
 * then specific; English: specific, then generic), see `set_street_language`
 * @param props.id Id of the combined street
 * @param props.language Saved language, none before the validation sets it
 * @param props.onChange Called after the language is saved
 * @param props.onError Called with the message of a failed request
 */
const StreetLanguageSelect = ({
    id,
    language,
    onChange,
    onError,
}: {
    id: number;
    language: StreetLanguage | null;
    onChange: () => void;
    onError: (message: string) => void;
}): JSX.Element => {
    const { t } = useTranslation();
    return (
        <label>
            {t('streetLanguageSelect.label')}{' '}
            <select
                value={language ?? ''}
                onChange={(e) =>
                    request('combinedStreets.setLanguage', { id, language: e.target.value })
                        .then(onChange)
                        .catch((error: Error) => onError(error.message))
                }
            >
                {language === null && <option value="">—</option>}
                {LANGUAGES.map((value) => (
                    <option key={value} value={value}>
                        {t(`streetLanguageSelect.languages.${value}`)}
                    </option>
                ))}
            </select>
        </label>
    );
};

export default StreetLanguageSelect;
