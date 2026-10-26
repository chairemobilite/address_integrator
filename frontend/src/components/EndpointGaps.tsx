import React, { JSX } from 'react';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaDetails from '@awesome.me/webawesome/dist/react/details/index.js';
import { request } from '../socket.js';

/** End of a street in one source without an end of the same street nearby in the other source (see `EndpointGap` in rust/backend/src/db/rqrr/osm_endpoint_gaps.rs) */
export type EndpointGap = {
    source: 'rqrr' | 'osm';
    name: string;
    /** `[lon, lat]` */
    end: [number, number];
    /** `[lon, lat]` of the nearest end of the same street in the other source, or of the closest point of that street when the end is far */
    other_point: [number, number];
    /** Distance to the nearest end of the same street in the other source */
    distance_meters: number;
    /** Name, in the other source, of the street at this end, which may differ from `name` */
    other_name_at_end: string | null;
};

const SOURCE_LABELS = { rqrr: 'RQRR', osm: 'OSM' };

/**
 * Text describing a gap, e.g. "Chemin Turjo : OSM, 665 m (RQRR ici : Chemin Vincent)", with the street name of the
 * other source at the end when it differs, ignoring case
 * @param gap Endpoint gap
 */
export const describeEndpointGap = (gap: EndpointGap): string => {
    const other = SOURCE_LABELS[gap.source === 'rqrr' ? 'osm' : 'rqrr'];
    const otherName =
        gap.other_name_at_end !== null &&
        gap.other_name_at_end.toLowerCase() !== gap.name.toLowerCase()
            ? ` (${other} ici : ${gap.other_name_at_end})`
            : '';
    return `${gap.name} : ${SOURCE_LABELS[gap.source]}, ${Math.round(gap.distance_meters)} m${otherName}`;
};

type EndpointGapsProps = {
    /** Codes of the selected municipalities */
    municipalityCodes: number[];
    /** Changes after each OSM streets download, so the previous comparison is cleared */
    osmStreetsVersion: unknown;
    onSelect: (gap: EndpointGap) => void;
    onError: (message: string) => void;
};

/**
 * Side panel section comparing, on demand, the street ends of RQRR and OSM in the selected municipalities, and
 * listing the ends without a match in the other source, largest distance first
 * @param props.municipalityCodes Codes of the selected municipalities
 * @param props.osmStreetsVersion Changes after each OSM streets download
 * @param props.onSelect Called with the clicked gap
 * @param props.onError Called with the server error message
 */
const EndpointGaps = ({
    municipalityCodes,
    osmStreetsVersion,
    onSelect,
    onError,
}: EndpointGapsProps): JSX.Element => {
    const [gaps, setGaps] = React.useState<EndpointGap[]>();
    const [comparing, setComparing] = React.useState(false);
    const codesKey = municipalityCodes.join(',');

    React.useEffect(() => setGaps(undefined), [codesKey, osmStreetsVersion]);

    const compare = () => {
        setComparing(true);
        request<EndpointGap[]>('rqrr.osmEndpointGaps', municipalityCodes)
            .then(setGaps)
            .catch((e: Error) => onError(e.message))
            .finally(() => setComparing(false));
    };

    return (
        <WaDetails summary={`Extrémités RQRR / OSM${gaps ? ` (${gaps.length})` : ''}`}>
            <WaButton size="s" loading={comparing} onClick={compare}>
                Comparer les extrémités des rues
            </WaButton>
            {gaps?.length === 0 && <p>Aucun écart de plus de 10 m.</p>}
            {gaps && gaps.length > 0 && (
                <ul className="search-results">
                    {gaps.map((gap) => (
                        <li key={`${gap.source}${gap.end.join(',')}`}>
                            <button type="button" onClick={() => onSelect(gap)}>
                                {describeEndpointGap(gap)}
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </WaDetails>
    );
};

export default EndpointGaps;
