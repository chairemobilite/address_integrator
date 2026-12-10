import React, { JSX } from 'react';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import type { StreetDifference } from './combinedStreetModels.js';
import { nextStreetToCorrect, southToNorth } from './streetsToCorrect.js';

type Props = {
    /** RQRR road segments and OSM streets to correct in the selected municipalities, undefined while loading */
    streets: StreetDifference[] | undefined;
    /** Selected RQRR road segment or OSM street, if any */
    selected: Pick<StreetDifference, 'source' | 'id'> | undefined;
    /** Called with the next street to correct, to select it and show it on the map */
    onSelect: (street: StreetDifference) => void;
};

/**
 * Button going to the next street to correct after the selected one, from south to north, with their number:
 * the RQRR road segments and OSM streets differing from the other source, and the streets not combined or
 * combined with an error (see `to_correct` of `StreetStates` in rust/backend/src/api/rqrr.rs)
 * @param props.streets Streets to correct in the selected municipalities
 * @param props.selected Selected RQRR road segment or OSM street
 * @param props.onSelect Called with the next street to correct
 */
const NextStreetToCorrect = ({ streets, selected, onSelect }: Props): JSX.Element => {
    const { t } = useTranslation();
    const sorted = React.useMemo(() => southToNorth(streets ?? []), [streets]);
    // Last street given: it leaves the list once decided, and the next one is then looked for from there
    const lastStop = React.useRef<StreetDifference>(undefined);
    const openNext = () => {
        const next = nextStreetToCorrect(sorted, selected, lastStop.current);
        if (next) {
            lastStop.current = next;
            onSelect(next);
        }
    };
    return (
        <>
            <WaButton
                size="s"
                variant="brand"
                loading={streets === undefined}
                disabled={sorted.length === 0}
                title={t('nextStreetToCorrect.title')}
                onClick={openNext}
            >
                {t('nextStreetToCorrect.next')}
            </WaButton>
            {streets !== undefined && (
                <p>{t('nextStreetToCorrect.count', { count: streets.length })}</p>
            )}
        </>
    );
};

export default NextStreetToCorrect;
