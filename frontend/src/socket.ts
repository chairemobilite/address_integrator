import { io } from 'socket.io-client';

/** Acknowledgement sent by the Rust server for every event (see `Status` in rust/backend/src/api/mod.rs) */
type Status<T> = { status: 'ok'; result: T } | { status: 'error'; error: string };

/** Socket.IO connection to the Rust api-server (proxied by Vite in development) */
export const socket = io();

/**
 * Emit an event and wait for its acknowledgement
 * @param event Socket event name, e.g. `municipalities.search`
 * @param arg Event argument
 * @returns The `result` of the acknowledgement; rejects with the server error message
 */
export const request = async <T>(event: string, arg: unknown): Promise<T> => {
    const status: Status<T> = await socket.emitWithAck(event, arg);
    if (status.status === 'error') {
        throw new Error(status.error);
    }
    return status.result;
};
