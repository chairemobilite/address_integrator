import React, { JSX } from 'react';

import { request } from '../socket.js';
import type { StreetLanguage } from './combinedStreetModels.js';

/** Labels of the street languages */
const LANGUAGES: Record<StreetLanguage, string> = { fr: 'Français', en: 'Anglais' };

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
}): JSX.Element => (
    <label>
        Langue du nom :{' '}
        <select
            value={language ?? ''}
            onChange={(e) =>
                request('combinedStreets.setLanguage', { id, language: e.target.value })
                    .then(onChange)
                    .catch((error: Error) => onError(error.message))
            }
        >
            {language === null && <option value="">—</option>}
            {Object.entries(LANGUAGES).map(([value, label]) => (
                <option key={value} value={value}>
                    {label}
                </option>
            ))}
        </select>
    </label>
);

export default StreetLanguageSelect;
