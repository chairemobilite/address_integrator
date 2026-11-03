import { describe, expect, test } from 'vitest';

import { formatUrlView, parseUrlView } from '../map/urlView.js';

describe('parseUrlView', () => {
    test.each([
        ['/47.40923/-61.88720/14.50', { latitude: 47.40923, longitude: -61.8872, zoom: 14.5 }],
        ['/47.4/-61.9/13/', { latitude: 47.4, longitude: -61.9, zoom: 13 }],
        ['/', undefined],
        ['/47.4/-61.9', undefined],
        ['/47.4/-61.9/13/1', undefined],
        ['/abc/-61.9/13', undefined],
        ['/91/-61.9/13', undefined],
        ['/47.4/-181/13', undefined],
        ['/47.4/-61.9/25', undefined],
    ])('%s', (pathname, expected) => {
        expect(parseUrlView(pathname)).toEqual(expected);
    });
});

test('formatUrlView is parsed back', () => {
    const view = { latitude: 47.409236, longitude: -61.887196, zoom: 14.457 };
    expect(formatUrlView(view)).toBe('/47.40924/-61.88720/14.46');
    expect(parseUrlView(formatUrlView(view))).toEqual({
        latitude: 47.40924,
        longitude: -61.8872,
        zoom: 14.46,
    });
});
