import { io } from 'socket.io-client';

/** Acknowledgement sent by the Rust server for every event (see `Status` in rust/backend/src/api/mod.rs) */
type Status<T> = { status: 'ok'; result: T } | { status: 'error'; error: string };

/** Socket.IO connection to the Rust api-server (proxied by Vite in development) */
export const socket = io();

/** Error of a request whose acknowledgement cannot come: the api-server is unreachable or was stopped */
const NO_SERVER_MESSAGE =
    'Le serveur (api-server) ne répond pas : requête annulée. Relancez-le, puis réessayez.';

/**
 * Emit an event and wait for its acknowledgement. Socket.IO keeps an event until the server is connected and
 * never gives up on its acknowledgement: the request is rejected when the connection fails or is lost before the
 * acknowledgement, which then cannot come (the server replies on the connection of the event).
 * @param event Socket event name, e.g. `municipalities.search`
 * @param arg Event argument
 * @returns The `result` of the acknowledgement; rejects with the server error message, or when the server is
 * unreachable or disconnected
 */
export const request = <T>(event: string, arg: unknown): Promise<T> =>
    new Promise<T>((resolve, reject) => {
        const noServer = () => reject(new Error(NO_SERVER_MESSAGE));
        socket.once('disconnect', noServer);
        socket.once('connect_error', noServer);
        socket
            .emitWithAck(event, arg)
            .then((status: Status<T>) =>
                status.status === 'error' ? reject(new Error(status.error)) : resolve(status.result)
            )
            .catch(reject)
            .finally(() => {
                socket.off('disconnect', noServer);
                socket.off('connect_error', noServer);
            });
    });
