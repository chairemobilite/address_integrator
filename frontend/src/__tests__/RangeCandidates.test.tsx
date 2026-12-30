import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import RangeCandidates from '../components/RangeCandidates.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn(() => Promise.resolve(null)) }));

/** Civic number 9 of the range in the decisions */
const address = { source: 'pr', id_provinc: '0102', numero: 9, odonyme: 'CHEMIN HEAD' };

describe('RangeCandidates', () => {
    afterEach(cleanup);

    test.each([
        {
            description: 'a checked civic number is kept',
            kept: false,
            expectedRequest: ['addresses.decide', { ...address, action: 'keep' }],
        },
        {
            description:
                'an unchecked one has its action cancelled alone, its other decisions kept',
            kept: true,
            expectedRequest: ['addresses.undoAction', address],
        },
    ])('$description', async ({ kept, expectedRequest }) => {
        vi.mocked(request).mockClear();
        const onChange = vi.fn();
        render(
            <RangeCandidates
                idProvinc={address.id_provinc}
                street={address.odonyme}
                candidates={[{ numero: address.numero, sources: ['dgeq'], conservee: kept }]}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
        fireEvent.click(screen.getByRole('checkbox'));
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([expectedRequest]);
    });
});
