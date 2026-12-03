import { describe, expect, test } from 'vitest';

import { formatDuration } from '../components/actionTypes.js';

describe('formatDuration', () => {
    test.each([
        { description: 'zero', seconds: 0, expected: '0 s (0:00)' },
        { description: 'less than a minute', seconds: 9, expected: '9 s (0:09)' },
        { description: 'minutes and seconds', seconds: 125, expected: '125 s (2:05)' },
        { description: 'more than an hour', seconds: 3725, expected: '3725 s (62:05)' },
    ])('$description', ({ seconds, expected }) => {
        expect(formatDuration(seconds)).toEqual(expected);
    });
});
