import { io } from 'socket.io-client';

import i18n from './i18n.js';
import { startRequest } from './requestActivity.js';

/** Acknowledgement sent by the Rust server for every event (see `Status` in rust/backend/src/api/mod.rs) */
type Status<T> = { status: 'ok'; result: T } | { status: 'error'; error: string };

/** Socket.IO connection to the Rust api-server (proxied by Vite in development) */
export const socket = io();

/**
 * Emit an event and wait for its acknowledgement. Socket.IO keeps an event until the server is connected and
 * never gives up on its acknowledgement: the request is rejected when the connection fails or is lost before the
 * acknowledgement, which then cannot come (the server replies on the connection of the event). An event kept
 * by Socket.IO when its request is rejected is dropped: sent at the next connection, it would run an action the
 * user was told had failed, a second time when the user did it again. The request is recorded until then (see
 * requestActivity.ts).
 * @param event Socket event name, e.g. `municipalities.search`
 * @param arg Event argument
 * @returns The `result` of the acknowledgement; rejects with the server error message, or when the server is
 * unreachable or disconnected
 */
export const request = <T>(event: string, arg: unknown): Promise<T> => {
    const endRequest = startRequest();
    return new Promise<T>((resolve, reject) => {
        // The acknowledgement cannot come: the api-server is unreachable or was stopped
        const noServer = () => {
            const index = kept ? socket.sendBuffer.indexOf(kept) : -1;
            if (index >= 0) {
                socket.sendBuffer.splice(index, 1);
            }
            reject(new Error(i18n.t('socket.noServer')));
        };
        socket.once('disconnect', noServer);
        socket.once('connect_error', noServer);
        const keptBefore = socket.sendBuffer.length;
        const acknowledgement = socket.emitWithAck(event, arg);
        // The event when Socket.IO keeps it for the next connection, added last to its buffer
        const kept =
            socket.sendBuffer.length > keptBefore ? socket.sendBuffer[keptBefore] : undefined;
        acknowledgement
            .then((status: Status<T>) =>
                status.status === 'error' ? reject(new Error(status.error)) : resolve(status.result)
            )
            .catch(reject)
            .finally(() => {
                socket.off('disconnect', noServer);
                socket.off('connect_error', noServer);
            });
    }).finally(endRequest);
};
