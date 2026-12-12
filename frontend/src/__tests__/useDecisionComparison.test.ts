import { afterEach, describe, expect, test, vi } from 'vitest';
import { renderHook, waitFor } from '@testing-library/react';

import { useDecisionComparison } from '../components/useDecisionComparison.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));

const CODES = [65005, 66023];
const KEYS = { 65005: ['rue a', 'rue b'], 66023: [] };

/** Hook with the differing keys `KEYS` at the last comparison */
const renderComparison = (props: { municipalityCodes?: number[]; isCombining?: boolean } = {}) => {
    const callbacks = { onDifferingKeys: vi.fn(), onCompared: vi.fn(), onError: vi.fn() };
    const { result } = renderHook(() =>
        useDecisionComparison({
            municipalityCodes: CODES,
            isCombining: true,
            differingKeys: KEYS,
            ...props,
            ...callbacks,
        })
    );
    return { recordDecision: result.current, ...callbacks };
};

describe('useDecisionComparison', () => {
    afterEach(() => {
        vi.mocked(request).mockReset();
    });

    test('compares the map at once when the differing keys did not change', async () => {
        vi.mocked(request).mockResolvedValue({ 65005: ['rue a', 'rue b'], 66023: [] });
        const { recordDecision, onDifferingKeys, onCompared } = renderComparison();

        recordDecision();

        await waitFor(() => expect(onCompared).toHaveBeenCalledTimes(1));
        expect(request).toHaveBeenCalledWith('rqrr.differingKeys', CODES);
        expect(onDifferingKeys).toHaveBeenCalledWith({ 65005: ['rue a', 'rue b'], 66023: [] });
    });

    test('leaves the map to the combination when the differing keys of a municipality changed', async () => {
        const found = { 65005: ['rue a'], 66023: [] };
        vi.mocked(request).mockResolvedValue(found);
        const { recordDecision, onDifferingKeys, onCompared } = renderComparison();

        recordDecision();

        await waitFor(() => expect(onDifferingKeys).toHaveBeenCalledWith(found));
        expect(onCompared).not.toHaveBeenCalled();
    });

    test.each([
        { description: 'the streets are not combined', props: { isCombining: false } },
        { description: 'no municipality is selected', props: { municipalityCodes: [] } },
    ])('compares the map without reading the keys when $description', ({ props }) => {
        const { recordDecision, onCompared } = renderComparison(props);

        recordDecision();

        expect(onCompared).toHaveBeenCalledTimes(1);
        expect(request).not.toHaveBeenCalled();
    });

    test('compares the map and tells the error when the keys cannot be read', async () => {
        vi.mocked(request).mockRejectedValue(new Error('no server'));
        const { recordDecision, onCompared, onError } = renderComparison();

        recordDecision();

        await waitFor(() => expect(onCompared).toHaveBeenCalledTimes(1));
        expect(onError).toHaveBeenCalledWith('no server');
    });
});
