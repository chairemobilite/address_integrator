import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';

import en from './locales/en.json' with { type: 'json' };
import fr from './locales/fr.json' with { type: 'json' };

/** Languages of the interface; the first is the default */
const LANGUAGES = ['fr', 'en'] as const;
type Language = (typeof LANGUAGES)[number];

/** Key of the chosen language in the local storage of the browser */
const LANGUAGE_STORAGE_KEY = 'language';

const isLanguage = (value: string | null): value is Language =>
    LANGUAGES.includes(value as Language);

const storedLanguage = localStorage.getItem(LANGUAGE_STORAGE_KEY);

i18n.on('languageChanged', (language) => {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, language);
    document.documentElement.lang = language;
    document.title = i18n.t('app.title');
});

// With the resources given here, `init` is synchronous: `t` can be called as soon as this module is imported
i18n.use(initReactI18next).init({
    resources: { en: { translation: en }, fr: { translation: fr } },
    lng: isLanguage(storedLanguage) ? storedLanguage : LANGUAGES[0],
    fallbackLng: LANGUAGES[0],
    // React escapes the values
    interpolation: { escapeValue: false },
});

export default i18n;
