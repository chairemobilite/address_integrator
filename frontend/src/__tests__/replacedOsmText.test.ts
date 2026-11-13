import { describe, expect, test } from 'vitest';

import { replacedOsmText } from '../components/replacedOsmText.js';

describe('replacedOsmText', () => {
    test.each([
        {
            description: 'streets, addresses and buildings',
            replaced: { municipalityCode: 1042, streets: 12, addresses: 345, buildings: 0 },
            expected: '12 rues, 345 adresses, 0 bâtiments (1042)',
        },
        {
            description: 'addresses only',
            replaced: { municipalityCode: 1042, addresses: 345 },
            expected: '345 adresses (1042)',
        },
    ])('$description', ({ replaced, expected }) => {
        expect(replacedOsmText(replaced)).toEqual(expected);
    });
});
