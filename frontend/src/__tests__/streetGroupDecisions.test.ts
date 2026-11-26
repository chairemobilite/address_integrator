import { beforeEach, describe, expect, test, vi } from 'vitest';

import { applyGroupDecisions } from '../components/streetGroupDecisions.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));

const selected = { source: 'rqrr' as const, id: 1 };
const report = { kind: 'removed', note: 'Érodé par le littoral' };

/** Events sent to change the decisions of a street, with their argument */
const changes = () =>
    vi
        .mocked(request)
        .mock.calls.filter(([event]) => event.startsWith('rqrr.set'))
        .map(([event, arg]) => ({ event, arg }));

describe('applyGroupDecisions', () => {
    beforeEach(() => vi.mocked(request).mockReset());

    test.each([
        {
            description: 'gives the report of the selected street',
            ignored: false,
            savedReport: report,
            ids: [2],
            remove: false,
            expectedChanges: [{ event: 'rqrr.setReport', arg: { source: 'rqrr', id: 2, report } }],
            expectedChanged: true,
        },
        {
            description: 'gives the report of the selected street to several streets',
            ignored: false,
            savedReport: report,
            ids: [2, 3],
            remove: false,
            expectedChanges: [
                { event: 'rqrr.setReport', arg: { source: 'rqrr', id: 2, report } },
                { event: 'rqrr.setReport', arg: { source: 'rqrr', id: 3, report } },
            ],
            expectedChanged: true,
        },
        {
            description: 'changes nothing without street',
            ignored: true,
            savedReport: report,
            ids: [],
            remove: false,
            expectedChanges: [],
            expectedChanged: false,
        },
        {
            description: 'removes the ignored difference and the report of the selected street',
            ignored: true,
            savedReport: report,
            ids: [2],
            remove: true,
            expectedChanges: [
                {
                    event: 'rqrr.setDifferenceIgnored',
                    arg: { source: 'rqrr', id: 2, ignored: false },
                },
                { event: 'rqrr.setReport', arg: { source: 'rqrr', id: 2, report: null } },
            ],
            expectedChanged: true,
        },
        {
            description: 'gives the ignored difference of the selected street',
            ignored: true,
            savedReport: null,
            ids: [2],
            remove: false,
            expectedChanges: [
                {
                    event: 'rqrr.setDifferenceIgnored',
                    arg: { source: 'rqrr', id: 2, ignored: true },
                },
            ],
            expectedChanged: true,
        },
        {
            description: 'changes nothing without decision on the selected street',
            ignored: false,
            savedReport: null,
            ids: [2],
            remove: true,
            expectedChanges: [],
            expectedChanged: false,
        },
    ])(
        '$description',
        async ({ ignored, savedReport, ids, remove, expectedChanges, expectedChanged }) => {
            vi.mocked(request).mockImplementation((event) =>
                Promise.resolve(
                    event === 'rqrr.ignoredDifference'
                        ? ignored
                        : event === 'rqrr.report'
                          ? savedReport
                          : null
                )
            );
            expect(await applyGroupDecisions(selected, ids, remove)).toEqual(expectedChanged);
            expect(changes()).toEqual(expectedChanges);
        }
    );
});
