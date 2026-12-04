import { afterEach, describe, expect, test } from 'vitest';

import i18n from '../i18n.js';
import en from '../locales/en.json' with { type: 'json' };
import fr from '../locales/fr.json' with { type: 'json' };

/**
 * Keys of the translations, nested keys joined by dots
 * @param translations Translations of a language
 * @param prefix Key of the parent, empty at the root
 */
const keys = (translations: object, prefix = ''): string[] =>
    Object.entries(translations).flatMap(([key, value]) =>
        typeof value === 'object'
            ? keys(value, `${prefix}${key}.`)
            : [`${prefix}${key}`.replace(/_(one|other)$/, '')]
    );

describe('locales', () => {
    test('English and French have the same keys', () => {
        expect([...new Set(keys(en))].sort()).toEqual([...new Set(keys(fr))].sort());
    });
});

describe('changeLanguage', () => {
    afterEach(() => i18n.changeLanguage('fr'));

    test.each([
        { language: 'en', title: 'Street name and address validator' },
        { language: 'fr', title: "Validateur d'odonymes et d'adresses" },
    ])('$language: saved, set on the page and used by t', async ({ language, title }) => {
        await i18n.changeLanguage(language);
        expect(localStorage.getItem('language')).toEqual(language);
        expect(document.documentElement.lang).toEqual(language);
        expect(document.title).toEqual(title);
        expect(i18n.t('app.title')).toEqual(title);
    });
});
