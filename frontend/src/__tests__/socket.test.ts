import { beforeEach, describe, expect, test, vi } from 'vitest';

/** Fake Socket.IO socket: its listeners, the events it keeps for the next connection when not connected, and the
 * acknowledgement of the event emitted, settled by each test */
const fake = vi.hoisted(() => {
    const listeners = new Map<string, Set<() => void>>();
    return {
        listeners,
        connected: true,
        sendBuffer: [] as { data: unknown[] }[],
        ack: {} as { resolve: (status: unknown) => void; reject: (error: Error) => void },
        /** Events emitted without acknowledgement, with their argument */
        emitted: [] as unknown[][],
        trigger: (event: string) =>
            [...(listeners.get(event) ?? [])].forEach((listener) => listener()),
    };
});

vi.mock('socket.io-client', () => ({
    io: () => ({
        once: (event: string, listener: () => void) => {
            fake.listeners.set(event, (fake.listeners.get(event) ?? new Set()).add(listener));
        },
        off: (event: string, listener: () => void) => fake.listeners.get(event)?.delete(listener),
        sendBuffer: fake.sendBuffer,
        emit: (event: string, arg: unknown) => fake.emitted.push([event, arg]),
        emitWithAck: (event: string, arg: unknown) => {
            if (!fake.connected) {
                fake.sendBuffer.push({ data: [event, arg] });
            }
            return new Promise((resolve, reject) => {
                fake.ack = { resolve, reject };
            });
        },
    }),
}));

import { hasPendingRequest } from '../requestActivity.js';
import { request } from '../socket.js';

/** Number of listeners left on the fake socket */
const listenerCount = () =>
    [...fake.listeners.values()].reduce((count, set) => count + set.size, 0);

describe('request', () => {
    beforeEach(() => {
        fake.listeners.clear();
        fake.connected = true;
        fake.sendBuffer.length = 0;
        fake.emitted.length = 0;
        vi.restoreAllMocks();
    });

    test('result of the acknowledgement', async () => {
        const result = request<number[]>('municipalities.search', '1023');
        fake.ack.resolve({ status: 'ok', result: [1023] });
        await expect(result).resolves.toEqual([1023]);
        expect(listenerCount()).toBe(0);
    });

    test('error of the server', async () => {
        const result = request('addresses.doesNotExist', 1023);
        fake.ack.resolve({ status: 'error', error: 'Unknown event' });
        await expect(result).rejects.toThrow('Unknown event');
    });

    test.each([
        { description: 'answered', status: { status: 'ok', result: 1 } },
        { description: 'failed', status: { status: 'error', error: 'Unknown event' } },
    ])('pending until $description', async ({ status }) => {
        expect(hasPendingRequest()).toBe(false);
        const result = request('addresses.matched', {});
        expect(hasPendingRequest()).toBe(true);
        fake.ack.resolve(status);
        await result.catch(() => undefined);
        expect(hasPendingRequest()).toBe(false);
    });

    test.each([
        { description: 'long: reported to the server', durationMs: 200, expected: true },
        { description: 'short: not reported', durationMs: 199, expected: false },
    ])('duration of an answered request, $description', async ({ durationMs, expected }) => {
        const START_MS = 1000;
        const now = vi.spyOn(performance, 'now').mockReturnValue(START_MS);
        const result = request('rqrr.osmMismatches', [1023]);
        now.mockReturnValue(START_MS + durationMs);
        fake.ack.resolve({ status: 'ok', result: null });
        await result;
        expect(fake.emitted).toEqual(
            expected ? [['requests.duration', { event: 'rqrr.osmMismatches', durationMs }]] : []
        );
    });

    test.each(['disconnect', 'connect_error'])('%s before the acknowledgement', async (event) => {
        const result = request('addresses.matched', {});
        fake.trigger(event);
        await expect(result).rejects.toThrow('api-server');
    });

    test('event kept for the next connection: dropped when its request is rejected', async () => {
        fake.connected = false;
        const other = { data: ['municipalities.search', '1023'] };
        fake.sendBuffer.push(other);
        const result = request('addresses.decide', { action: 'ignore' });
        expect(fake.sendBuffer).toHaveLength(2);
        fake.trigger('connect_error');
        await expect(result).rejects.toThrow('api-server');
        expect(fake.sendBuffer).toEqual([other]);
    });
});
