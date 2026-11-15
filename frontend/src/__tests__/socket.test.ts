import { beforeEach, describe, expect, test, vi } from 'vitest';

/** Fake Socket.IO socket: its listeners, and the acknowledgement of the event emitted, settled by each test */
const fake = vi.hoisted(() => {
    const listeners = new Map<string, Set<() => void>>();
    return {
        listeners,
        ack: {} as { resolve: (status: unknown) => void; reject: (error: Error) => void },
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
        emitWithAck: () =>
            new Promise((resolve, reject) => {
                fake.ack = { resolve, reject };
            }),
    }),
}));

import { request } from '../socket.js';

/** Number of listeners left on the fake socket */
const listenerCount = () =>
    [...fake.listeners.values()].reduce((count, set) => count + set.size, 0);

describe('request', () => {
    beforeEach(() => fake.listeners.clear());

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

    test.each(['disconnect', 'connect_error'])('%s before the acknowledgement', async (event) => {
        const result = request('addresses.matched', {});
        fake.trigger(event);
        await expect(result).rejects.toThrow('api-server');
    });
});
