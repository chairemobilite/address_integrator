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
