import React, { JSX } from 'react';

import { request } from '../socket.js';

/** Difference of a street with the other source (see `OsmMismatchReason` in rust/backend/src/db/rqrr/osm_mismatch_reason.rs) */
export type OsmMismatchReason = {
    name: string;
    /** Name of the street of the other source covering most of this one, null when none is near */
    other_name: string | null;
    /** Length farther than 10 m from the streets of the other source with the same name, null when it has none */
    outside_meters: number | null;
};

const SOURCE_LABELS = { rqrr: 'RQRR', osm: 'OSM' };

/**
 * Text telling what differs and, for an OSM street, what to correct in OSM, e.g.
 * "Nom différent dans RQRR : « Chemin Boudreau (Cap-aux-Meules) ». Ajouter ref_name=Chemin Boudreau (Cap-aux-Meules)"
 * @param reason Difference with the other source
 * @param source Source of the street
 */
export const describeOsmMismatch = (reason: OsmMismatchReason, source: 'rqrr' | 'osm'): string => {
    const other = SOURCE_LABELS[source === 'rqrr' ? 'osm' : 'rqrr'];
    // A different name here comes first: the streets with the same name may be elsewhere in the municipality
    if (reason.other_name === null || reason.other_name === reason.name) {
        return reason.outside_meters !== null
            ? `Géométrie : ${Math.round(reason.outside_meters)} m à plus de 10 m de « ${reason.name} » dans ${other} (rue trop longue ou mal tracée dans une des sources)`
            : `Absente de ${other} à cet endroit`;
    }
    const withoutDiscriminator = reason.other_name.replace(/ \([^)]*\)$/, '');
    const refName =
        withoutDiscriminator !== reason.other_name ? ` et ref_name=${reason.other_name}` : '';
    const fix =
        source !== 'osm'
            ? ''
            : withoutDiscriminator === reason.name
              ? `. Ajouter ref_name=${reason.other_name}`
              : // Same letters: only the spelling (e.g. the case of the determinant) is to correct
                withoutDiscriminator.toLowerCase() === reason.name.toLowerCase()
                ? `. Corriger name=${withoutDiscriminator}${refName}`
                : `. Corriger name=${withoutDiscriminator}${refName}, ou garder le nom usuel avec official_name=${withoutDiscriminator}`;
    return `Nom différent dans ${other} : « ${reason.other_name} »${fix}`;
};

type Props = {
    source: 'rqrr' | 'osm';
    /** Id of the RQRR road segment or of the OSM street */
    id: number;
    /** Changes after each OSM streets download, to compare again */
    osmStreetsVersion: unknown;
    onError: (message: string) => void;
};

/**
 * Differences of the selected RQRR road segment or OSM street with the other source, nothing when it matches
 * @param props.source Source of the selected street
 * @param props.id Id of the selected street
 * @param props.osmStreetsVersion Changes after each OSM streets download
 * @param props.onError Called with the server error message
 */
const OsmMismatchReasons = ({
    source,
    id,
    osmStreetsVersion,
    onError,
}: Props): JSX.Element | null => {
    const [reasons, setReasons] = React.useState<OsmMismatchReason[]>([]);

    React.useEffect(() => {
        setReasons([]);
        // Ignore responses of streets replaced by a newer one
        let current = true;
        request<OsmMismatchReason[]>('rqrr.osmMismatch', { source, id })
            .then((found) => current && setReasons(found))
            .catch((e: Error) => onError(e.message));
        return () => {
            current = false;
        };
    }, [source, id, osmStreetsVersion, onError]);

    if (reasons.length === 0) {
        return null;
    }
    return (
        <ul className="error">
            {reasons.map((reason) => (
                <li key={reason.name}>{describeOsmMismatch(reason, source)}</li>
            ))}
        </ul>
    );
};

export default OsmMismatchReasons;
