import React from 'react';
import { useTranslation } from 'react-i18next';
import WaSpinner from '@awesome.me/webawesome/dist/react/spinner/index.js';

import { hasPendingRequest, subscribeToRequests } from '../requestActivity.js';

/**
 * Time the indicator stays once no request waits for its answer, in milliseconds. Chosen by us: the requests
 * following an action are sent one after the other, the next one when the previous one is answered, and the
 * indicator would blink between them.
 */
const HIDE_DELAY_MS = 300;

/**
 * Indicator shown while the api-server works on a request of the interface, e.g. after an action, until the
 * streets are compared and combined again: nothing else tells the user that the result is not shown yet.
 */
const RequestActivity = (): React.JSX.Element | null => {
    const { t } = useTranslation();
    const isPending = React.useSyncExternalStore(subscribeToRequests, hasPendingRequest);
    const [isShown, setIsShown] = React.useState(isPending);

    React.useEffect(() => {
        if (isPending) {
            setIsShown(true);
            return;
        }
        const timeout = setTimeout(() => setIsShown(false), HIDE_DELAY_MS);
        return () => clearTimeout(timeout);
    }, [isPending]);

    return isShown ? (
        <p className="request-activity" role="status">
            <WaSpinner /> {t('requestActivity.working')}
        </p>
    ) : null;
};

export default RequestActivity;
