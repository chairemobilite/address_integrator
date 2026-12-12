/**
 * Requests to the api-server waiting for their answer (see `request` in socket.ts), for the interface to show
 * that the server is working: an action of the user is followed by several requests, e.g. the comparison of the
 * streets and their combination, each taking seconds in a large municipality.
 */

/** Number of requests waiting for their answer */
let pendingCount = 0;
const listeners = new Set<() => void>();

/**
 * Record a request sent to the server
 * @returns The function to call once the request is answered or failed
 */
export const startRequest = (): (() => void) => {
    pendingCount += 1;
    listeners.forEach((listener) => listener());
    return () => {
        pendingCount -= 1;
        listeners.forEach((listener) => listener());
    };
};

/** Whether a request waits for its answer */
export const hasPendingRequest = (): boolean => pendingCount > 0;

/**
 * Follow the requests waiting for their answer (the `subscribe` of `React.useSyncExternalStore`)
 * @param listener Called when a request is sent, answered or failed
 * @returns The function ending the subscription
 */
export const subscribeToRequests = (listener: () => void): (() => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
};
