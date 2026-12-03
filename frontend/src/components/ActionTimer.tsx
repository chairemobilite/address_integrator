import React, { JSX, useEffect, useState } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import { ACTION_TYPES, formatDuration } from './actionTypes.js';

/** Interval of the refresh of the time shown while the timer runs, in milliseconds */
const REFRESH_INTERVAL_MS = 250;

/**
 * Timer of an action done by hand (e.g. correcting a street name in OSM), started and stopped by the user. Once
 * stopped, its duration is saved with the type of action chosen (see `ACTION_TYPES`), or canceled when it timed
 * something else, and the timer starts again from zero. Started again before either, it goes on from its duration.
 * @param props.onError Called with the message of a failed request
 */
const ActionTimer = ({ onError }: { onError: (message: string) => void }): JSX.Element => {
    // Duration of the previous runs, and start of the current run (`Date.now()`), null when stopped: the time
    // shown does not drift with the intervals, which a background tab slows down
    const [previousMs, setPreviousMs] = useState(0);
    const [startedAt, setStartedAt] = useState<number | null>(null);
    const [now, setNow] = useState(Date.now());
    const [action, setAction] = useState('');
    const [saving, setSaving] = useState(false);

    useEffect(() => {
        if (startedAt === null) {
            return;
        }
        const interval = setInterval(() => setNow(Date.now()), REFRESH_INTERVAL_MS);
        return () => clearInterval(interval);
    }, [startedAt]);

    const running = startedAt !== null;
    const seconds = Math.floor((previousMs + (running ? now - startedAt : 0)) / 1000);

    const toggle = () => {
        const time = Date.now();
        if (running) {
            setPreviousMs(previousMs + time - startedAt);
            setStartedAt(null);
        } else {
            setStartedAt(time);
        }
        setNow(time);
    };

    const reset = () => {
        setPreviousMs(0);
        setAction('');
    };

    const save = () => {
        setSaving(true);
        request('actionTimings.save', { action, durationSeconds: seconds })
            .then(reset)
            .catch((error: Error) => onError(error.message))
            .finally(() => setSaving(false));
    };

    return (
        <div className="action-timer">
            <strong>{formatDuration(seconds)}</strong>{' '}
            <WaButton size="s" variant={running ? 'danger' : 'brand'} onClick={toggle}>
                {running ? 'Arrêter' : 'Démarrer'}
            </WaButton>
            {!running && seconds > 0 && (
                <p>
                    <select value={action} onChange={(e) => setAction(e.target.value)}>
                        <option value="">Type d’action…</option>
                        {ACTION_TYPES.map(({ value, label }) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>{' '}
                    <WaButton size="s" disabled={action === '' || saving} onClick={save}>
                        Enregistrer
                    </WaButton>{' '}
                    <WaButton size="s" appearance="outlined" disabled={saving} onClick={reset}>
                        Annuler
                    </WaButton>
                </p>
            )}
        </div>
    );
};

export default ActionTimer;
