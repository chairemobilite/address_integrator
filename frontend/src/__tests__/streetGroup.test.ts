import { describe, expect, test } from 'vitest';

import { toggledGroupIds } from '../components/streetGroup.js';

describe('toggledGroupIds', () => {
    test.each([
        {
            description: 'adds a street to an empty group',
            groupIds: [],
            clickedId: 2,
            expected: [2],
        },
        {
            description: 'adds a street after the others',
            groupIds: [2],
            clickedId: 3,
            expected: [2, 3],
        },
        {
            description: 'removes a street of the group',
            groupIds: [2, 3],
            clickedId: 2,
            expected: [3],
        },
        {
            description: 'keeps the selected street out of the group',
            groupIds: [2],
            clickedId: 1,
            expected: [2],
        },
    ])('$description', ({ groupIds, clickedId, expected }) => {
        expect(toggledGroupIds(groupIds, 1, clickedId)).toEqual(expected);
    });
});
