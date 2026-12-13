import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import type { StreetDifference } from './combinedStreetModels.js';
import { inCorrectionOrder, nextStreetToCorrect } from './streetsToCorrect.js';

type Props = {
    /** RQRR road segments and OSM streets to correct in the selected municipalities, undefined while loading */
    streets: StreetDifference[] | undefined;
    /** Selected RQRR road segment or OSM street, if any */
    selected: Pick<StreetDifference, 'source' | 'id'> | undefined;
    /** Incremented after the difference of the selected street is ignored or reported: the next street to
     * correct is then selected, when the option is on and the selected street was to correct */
    decidedVersion: number;
    /** Called with the next street to correct, to select it and show it on the map */
    onSelect: (street: StreetDifference) => void;
};

/** `localStorage` key of the option going to the next street after a decision, on unless `false` */
const ADVANCE_KEY = 'nextStreetAfterDecision';

/**
 * Button going to the next street to correct after the selected one, in their order (see `inCorrectionOrder`),
 * with their number:
 * the RQRR road segments and OSM streets differing from the other source, and the streets not combined or
 * combined with an error (see `to_correct` of `StreetStates` in rust/backend/src/api/rqrr.rs). A street whose
 * OSM streets miss the discriminator of the RQRR is one stop, given once: it is to correct in OSM. With its option,
 * kept in the browser, the next street is also selected after each decision on the selected one.
 * @param props.streets Streets to correct in the selected municipalities
 * @param props.selected Selected RQRR road segment or OSM street
 * @param props.decidedVersion Incremented after a decision on the selected street
 * @param props.onSelect Called with the next street to correct
 */
const NextStreetToCorrect = ({
    streets,
    selected,
    decidedVersion,
    onSelect,
}: Props): JSX.Element => {
    const { t } = useTranslation();
    const sorted = React.useMemo(() => inCorrectionOrder(streets ?? []), [streets]);
    // Streets missing an OSM `official_name` already given (`source-id`): no decision takes them off the list,
    // so they are set aside, until the page is loaded again, not to stop at them at each round
    const [seen, setSeen] = React.useState<string[]>([]);
    const stopKey = (street: StreetDifference) => `${street.source}-${street.id}`;
    const remaining = sorted.filter((street) => !seen.includes(stopKey(street)));
    // Last street given: it leaves the list once decided, and the next one is then looked for from there
    const lastStop = React.useRef<StreetDifference>(undefined);
    const openNext = () => {
        const next = nextStreetToCorrect(remaining, selected, lastStop.current);
        if (next) {
            lastStop.current = next;
            if (next.step === 'official_name') {
                setSeen((current) => [...current, stopKey(next)]);
            }
            onSelect(next);
        }
    };
    const [advances, setAdvances] = React.useState(
        () => localStorage.getItem(ADVANCE_KEY) !== 'false'
    );
    React.useEffect(() => localStorage.setItem(ADVANCE_KEY, String(advances)), [advances]);
    const followedVersion = React.useRef(decidedVersion);
    React.useEffect(() => {
        if (decidedVersion === followedVersion.current) {
            return;
        }
        followedVersion.current = decidedVersion;
        const isToCorrect = sorted.some(
            (street) => street.source === selected?.source && street.id === selected.id
        );
        if (advances && isToCorrect) {
            openNext();
        }
    }, [decidedVersion]);
    return (
        <>
            <WaButton
                size="s"
                variant="brand"
                loading={streets === undefined}
                disabled={remaining.length === 0}
                title={t('nextStreetToCorrect.title')}
                onClick={openNext}
            >
                {t('nextStreetToCorrect.next')}
            </WaButton>
            {streets !== undefined && (
                <p>{t('nextStreetToCorrect.count', { count: streets.length })}</p>
            )}
            {sorted.length > remaining.length && (
                <p>
                    {t('nextStreetToCorrect.seen', { count: sorted.length - remaining.length })}{' '}
                    <button type="button" onClick={() => setSeen([])}>
                        {t('nextStreetToCorrect.seeAgain')}
                    </button>
                </p>
            )}
            <label>
                <input
                    type="checkbox"
                    checked={advances}
                    onChange={(e) => setAdvances(e.target.checked)}
                />{' '}
                {t('nextStreetToCorrect.advance')}
            </label>
        </>
    );
};

export default NextStreetToCorrect;
