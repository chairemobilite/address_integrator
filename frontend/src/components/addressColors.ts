/** Color of the addresses of each source, on the map and in the address counts (DGEQ has no position) */
export const ADDRESS_COLORS = {
    rqa: '#4a148c',
    pr: '#e91e63',
    osm: '#e65100',
    dgeq: '#00897b',
};

/**
 * Color of the addresses combined from the property registry and the RQA (light green), also from the DGEQ
 * (light blue), and of those without dwellings in the property registry, with or without the DGEQ (light pink)
 */
export const MATCHED_ADDRESS_COLORS = {
    prRqa: '#81c784',
    withoutFlats: '#f48fb1',
    prRqaDgeq: '#64b5f6',
    /** Combined addresses, whatever their sources, on a property registry or RQA point not placed by hand on its door
     * yet */
    toPlace: '#ffeb3b',
    /** RQA addresses of the clicked matched address, linked to its property registry point by a dashed line */
    rqaOfClicked: '#bdbdbd',
    /** Dashed line from the property registry point of the clicked matched address to its OSM addresses (pale OSM
     * orange) */
    osmOfClicked: '#ffb74d',
    /** Property registry addresses not combined yet */
    unmatched: '#8b0000',
};
