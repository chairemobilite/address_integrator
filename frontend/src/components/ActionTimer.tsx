import React, { JSX, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';
import { ACTION_TYPES, formatDuration } from './actionTypes.js';

/** Interval of the refresh of the time shown while the timer runs, in milliseconds */
const REFRESH_INTERVAL_MS = 250;
/** Number of items done in a timed action, before the user changes it */
const DEFAULT_ITEM_COUNT = 1;

/**
 * Timer of an action done by hand (e.g. correcting a street name in OSM), started and stopped by the user. Once
 * stopped, its duration is saved with the type of action chosen (see `ACTION_TYPES`) and the number of items done
 * in it (e.g. 2 streets corrected at once), or canceled when it timed something else, and the timer starts again
 * from zero. Started again before either, it goes on from its duration.
 * @param props.onError Called with the message of a failed request
 */
const ActionTimer = ({ onError }: { onError: (message: string) => void }): JSX.Element => {
    const { t } = useTranslation();
    // Duration of the previous runs, and start of the current run (`Date.now()`), null when stopped: the time
    // shown does not drift with the intervals, which a background tab slows down
    const [previousMs, setPreviousMs] = useState(0);
    const [startedAt, setStartedAt] = useState<number | null>(null);
    const [now, setNow] = useState(Date.now());
    const [action, setAction] = useState('');
    const [itemCount, setItemCount] = useState(DEFAULT_ITEM_COUNT);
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
        setItemCount(DEFAULT_ITEM_COUNT);
    };

    const save = () => {
        setSaving(true);
        request('actionTimings.save', { action, durationSeconds: seconds, itemCount })
            .then(reset)
            .catch((error: Error) => onError(error.message))
            .finally(() => setSaving(false));
    };

    return (
        <div className="action-timer">
            <strong>{formatDuration(seconds)}</strong>{' '}
            <WaButton size="s" variant={running ? 'danger' : 'brand'} onClick={toggle}>
                {running ? t('actionTimer.stop') : t('actionTimer.start')}
            </WaButton>
            {!running && seconds > 0 && (
                <p>
                    <select value={action} onChange={(e) => setAction(e.target.value)}>
                        <option value="">{t('actionTimer.actionType')}</option>
                        {ACTION_TYPES.map((value) => (
                            <option key={value} value={value}>
                                {t(`actionTypes.${value}`)}
                            </option>
                        ))}
                    </select>{' '}
                    <label>
                        {t('actionTimer.count')}{' '}
                        <input
                            type="number"
                            min={1}
                            step={1}
                            value={itemCount}
                            onChange={(e) => setItemCount(Number(e.target.value))}
                            className="action-timer-count"
                        />
                    </label>{' '}
                    <WaButton
                        size="s"
                        disabled={
                            action === '' || !Number.isInteger(itemCount) || itemCount < 1 || saving
                        }
                        onClick={save}
                    >
                        {t('common.save')}
                    </WaButton>{' '}
                    <WaButton size="s" appearance="outlined" disabled={saving} onClick={reset}>
                        {t('common.cancel')}
                    </WaButton>
                </p>
            )}
        </div>
    );
};

export default ActionTimer;
