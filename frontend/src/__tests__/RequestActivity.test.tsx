import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { act, cleanup, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import RequestActivity from '../components/RequestActivity.js';
import { startRequest } from '../requestActivity.js';

// jsdom does not provide ElementInternals (Web Awesome): a plain element instead
vi.mock('@awesome.me/webawesome/dist/react/spinner/index.js', async () => {
    const { createElement } = await import('react');
    return { default: () => createElement('span') };
});

const WORKING = 'Calcul en cours…';
/** Longer than the time the indicator stays once no request is pending */
const AFTER_HIDE_DELAY_MS = 1000;

describe('RequestActivity', () => {
    beforeEach(() => {
        vi.useFakeTimers();
    });
    afterEach(() => {
        cleanup();
        vi.useRealTimers();
    });

    test('shown while a request is pending, and between two requests following each other', () => {
        render(<RequestActivity />);
        expect(screen.queryByText(WORKING)).toBeNull();
        let endRequest = () => {};
        act(() => {
            endRequest = startRequest();
        });
        expect(screen.queryByText(WORKING)).not.toBeNull();
        // The next request is sent once the first one is answered
        act(() => {
            endRequest();
            endRequest = startRequest();
            vi.advanceTimersByTime(AFTER_HIDE_DELAY_MS);
        });
        expect(screen.queryByText(WORKING)).not.toBeNull();
        act(() => {
            endRequest();
        });
        expect(screen.queryByText(WORKING)).not.toBeNull();
        act(() => {
            vi.advanceTimersByTime(AFTER_HIDE_DELAY_MS);
        });
        expect(screen.queryByText(WORKING)).toBeNull();
    });
});
