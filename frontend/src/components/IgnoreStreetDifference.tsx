import React from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { request } from '../socket.js';

/** Texts of the button and of the ignored state, by source of the street */
const TEXTS = {
    rqrr: {
        ignore: 'Ignorer la différence de longueur RQRR pour ce tronçon',
        ignored: 'Différence de longueur avec OSM ignorée pour ce tronçon.',
    },
    osm: {
        ignore: 'Ignorer la différence OSM pour cette voie',
        ignored: 'Différence avec RQRR ignorée pour cette voie.',
    },
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Whether the street differs from the other source by its geometry, to offer to ignore it */
    hasGeometryDifference: boolean;
    /** Called after the segment is ignored or no longer ignored, to compare again */
    onChange: () => void;
    onError: (message: string) => void;
};

/**
 * Button ignoring the geometry difference of a RQRR road segment or OSM street with the other source,
 * or no longer ignoring it (see `ignored_differences`), e.g. a RQRR segment going on past the end of the
 * OSM street on a service track, or the second carriageway of an OSM street absent from RQRR
 * @param props.source Source of the street
 * @param props.id Id of the RQRR road segment or of the OSM street
 * @param props.hasGeometryDifference Whether the street differs from the other source by its geometry
 * @param props.onChange Called after the change
 * @param props.onError Called with the server error message
 */
const IgnoreStreetDifference = ({
    source,
    id,
    hasGeometryDifference,
    onChange,
    onError,
}: Props): React.JSX.Element | null => {
    const [ignored, setIgnored] = React.useState<boolean>();

    React.useEffect(() => {
        setIgnored(undefined);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<boolean>('rqrr.ignoredDifference', { source, id })
            .then((found) => current && setIgnored(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, onError]);

    const change = (ignore: boolean) => {
        request<null>('rqrr.setDifferenceIgnored', { source, id, ignored: ignore })
            .then(() => {
                setIgnored(ignore);
                onChange();
            })
            .catch((e: Error) => onError(e.message));
    };

    if (ignored) {
        return (
            <p>
                {TEXTS[source].ignored}{' '}
                <WaButton size="s" appearance="outlined" onClick={() => change(false)}>
                    Ne plus ignorer
                </WaButton>
            </p>
        );
    }
    if (ignored === undefined || !hasGeometryDifference) {
        return null;
    }
    return (
        <WaButton size="s" appearance="outlined" onClick={() => change(true)}>
            {TEXTS[source].ignore}
        </WaButton>
    );
};

export default IgnoreStreetDifference;
