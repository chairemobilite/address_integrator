import React from 'react';
import { Layer, Source, useMap } from 'react-map-gl/maplibre';
import WaSpinner from '@awesome.me/webawesome/dist/react/spinner/index.js';
import type { BBox, Feature, FeatureCollection } from 'geojson';
import type { ExpressionSpecification } from 'maplibre-gl';

import { request } from '../socket.js';
import { ADDRESS_COLORS, MATCHED_ADDRESS_COLORS } from './addressColors.js';
import {
    OSM_STATUS_COLORS,
    PRESENT_FILL_OPACITY,
    PRESENT_STROKE_WIDTH,
} from './osmAddressStatus.js';
import { withPointProperties } from './samePointAddresses.js';
import { AddressPoints } from './StreetAddresses.js';
import { unmatchedDecision } from './unmatchedReasons.js';

/** Radius in pixels of the OSM address points, smaller than the address points (`ADDRESS_POINT_RADIUS`) drawn over
 * them */
const OSM_POINT_RADIUS: ExpressionSpecification = [
    'interpolate',
    ['linear'],
    ['zoom'],
    12,
    1,
    18,
    2.5,
];

/** Radius in pixels of the addresses not combined, one and a half times the one of the other address points
 * (`ADDRESS_POINT_RADIUS`): they are the ones to validate, to find at a glance */
const UNMATCHED_POINT_RADIUS: ExpressionSpecification = [
    'interpolate',
    ['linear'],
    ['zoom'],
    12,
    3,
    18,
    6,
];

/** Minimum zoom of the matched addresses, same as `MIN_MATCHED_ADDRESSES_ZOOM` in the api-server */
const MIN_MATCHED_ADDRESSES_ZOOM = 12;

/** Minimum zoom of the OSM addresses and of the combined addresses already in OSM on their point (`presente`):
 * below, only the addresses to add or correct are shown */
const MIN_VALIDATED_ZOOM = 14;

/** Id of the map source, its clickable layer is followed by `-points` */
export const MATCHED_ADDRESSES_ID = 'matched-addresses';

/** Id of the map source of the OSM addresses, its clickable layer is followed by `-points` */
export const OSM_ADDRESSES_ID = 'osm-addresses';

/** Id of the map source and layer of the OSM address interpolation lines */
const OSM_INTERPOLATIONS_ID = 'osm-address-interpolations';

/** Id of the map source of the addresses not combined, its clickable layer is followed by `-points` */
export const UNMATCHED_ADDRESSES_ID = 'unmatched-addresses';

/** Addresses with `combinee` (with their OSM address accepted by hand or not), or without it and without a decision
 * taken by hand (see `unmatchedDecision`) */
const byCombined = (
    addresses: FeatureCollection | undefined,
    combined: boolean
): FeatureCollection => ({
    type: 'FeatureCollection',
    features: (addresses?.features ?? []).filter(
        (feature: Feature) =>
            feature.properties?.combinee === combined &&
            (combined || !unmatchedDecision(feature.properties))
    ),
});

/**
 * Simple addresses of the property registry found on the same street in the RQA (light green), and also in
 * the DGEQ (light blue), light pink for the units without dwellings, yellow for all of them until their point is placed
 * by hand on its door (`a_placer`), on the property registry points (see
 * `get_matched_addresses_geojson`), outlined by their OSM status (see `OSM_STATUS_COLORS`), and the property
 * registry addresses not combined yet in dark red when
 * `showUnmatched`, over the OSM addresses, smaller, in orange, and the OSM address interpolation lines, dashed, in
 * orange (their nodes are not OSM addresses). Below `MIN_VALIDATED_ZOOM`, the OSM addresses, the interpolation lines
 * and the combined addresses already in OSM on their point are hidden. Reloaded after each move,
 * nothing is loaded below `MIN_MATCHED_ADDRESSES_ZOOM`, with a spinner while loading. Must be a child of the react-map-gl `Map`.
 * @param props.showUnmatched Whether the addresses not combined yet (and not ignored) are shown
 * @param props.version Changed after a decision on an address, to load the addresses again
 * @param props.onMoveStart Called when the map starts moving: the addresses loaded before are no longer those in view
 * @param props.onLoaded Called with all the addresses in view after each load, with the bounds of the view as `bbox`,
 * none below the minimum zoom
 * @param props.onError Called with the message of a failed request
 */
const MatchedAddresses = ({
    showUnmatched,
    version,
    onMoveStart,
    onLoaded,
    onError,
}: {
    showUnmatched: boolean;
    version: number;
    onMoveStart: () => void;
    onLoaded: (addresses: FeatureCollection | undefined) => void;
    onError: (message: string) => void;
}): React.JSX.Element => {
    const { current: map } = useMap();
    const [addresses, setAddresses] = React.useState<FeatureCollection>();
    const [osmPoints, setOsmPoints] = React.useState<FeatureCollection>();
    const [osmInterpolations, setOsmInterpolations] = React.useState<FeatureCollection>();
    // Whether the OSM addresses and the combined addresses already in OSM are shown (see `MIN_VALIDATED_ZOOM`)
    const [showValidated, setShowValidated] = React.useState(true);
    const [loading, setLoading] = React.useState(false);

    React.useEffect(() => {
        if (!map) {
            return;
        }
        // Ignore responses of views replaced by a newer one
        let lastRequest = 0;
        const load = () => {
            const zoom = map.getZoom();
            const requestId = ++lastRequest;
            if (zoom < MIN_MATCHED_ADDRESSES_ZOOM) {
                setAddresses(undefined);
                setOsmPoints(undefined);
                setOsmInterpolations(undefined);
                setLoading(false);
                return;
            }
            setLoading(true);
            const mapBounds = map.getBounds();
            const bounds: BBox = [
                mapBounds.getWest(),
                mapBounds.getSouth(),
                mapBounds.getEast(),
                mapBounds.getNorth(),
            ];
            const view = { bounds, zoom };
            setShowValidated(zoom >= MIN_VALIDATED_ZOOM);
            if (zoom >= MIN_VALIDATED_ZOOM) {
                request<FeatureCollection>('addresses.osmPoints', view)
                    .then((found) => requestId === lastRequest && setOsmPoints(found))
                    .catch((e: Error) => onError(e.message));
                request<FeatureCollection>('addresses.osmInterpolations', view)
                    .then((found) => requestId === lastRequest && setOsmInterpolations(found))
                    .catch((e: Error) => onError(e.message));
            } else {
                setOsmPoints(undefined);
                setOsmInterpolations(undefined);
            }
            request<FeatureCollection>('addresses.matched', view)
                .then(
                    (found) => requestId === lastRequest && setAddresses({ ...found, bbox: bounds })
                )
                .catch((e: Error) => onError(e.message))
                .finally(() => requestId === lastRequest && setLoading(false));
        };
        const startMove = () => {
            lastRequest++;
            onMoveStart();
        };
        load();
        map.on('movestart', startMove);
        map.on('moveend', load);
        return () => {
            lastRequest++;
            map.off('movestart', startMove);
            map.off('moveend', load);
        };
    }, [map, version, onMoveStart, onError]);

    React.useEffect(() => onLoaded(addresses), [addresses, onLoaded]);
    const matched = React.useMemo(() => {
        const combined = byCombined(addresses, true);
        return withPointProperties({
            ...combined,
            features: combined.features.filter(
                (feature) => showValidated || feature.properties?.osm !== 'presente'
            ),
        });
    }, [addresses, showValidated]);
    const unmatched = React.useMemo(() => byCombined(addresses, false), [addresses]);

    return (
        <>
            {loading && <WaSpinner className="map-loading" />}
            {osmInterpolations && (
                <Source id={OSM_INTERPOLATIONS_ID} type="geojson" data={osmInterpolations}>
                    <Layer
                        id={OSM_INTERPOLATIONS_ID}
                        type="line"
                        paint={{
                            'line-color': ADDRESS_COLORS.osm,
                            'line-width': 1.5,
                            'line-dasharray': [3, 2],
                        }}
                    />
                </Source>
            )}
            <AddressPoints
                id={OSM_ADDRESSES_ID}
                color={ADDRESS_COLORS.osm}
                addresses={osmPoints}
                radius={OSM_POINT_RADIUS}
                strokeWidth={0}
            />
            <AddressPoints
                id={MATCHED_ADDRESSES_ID}
                color={[
                    'case',
                    ['==', ['get', 'a_placer'], true],
                    MATCHED_ADDRESS_COLORS.toPlace,
                    ['!', ['get', 'logements']],
                    MATCHED_ADDRESS_COLORS.withoutFlats,
                    ['get', 'dgeq'],
                    MATCHED_ADDRESS_COLORS.prRqaDgeq,
                    MATCHED_ADDRESS_COLORS.prRqa,
                ]}
                addresses={matched}
                // The civic numbers combined on the same point, side by side
                label="etiquette_point"
                // Outline: in OSM on the point (wide, pale green, the point faded), on the point with a missing
                // address tag or another postal code (amber), farther (OSM orange), on another section of the
                // street (purple) or on several OSM points (red), thicker when the OSM address is a building or
                // relation, at its center, rather than a node; for the worst status of the addresses on the point
                // (`osm_point`, see `withPointProperties`)
                strokeColor={[
                    'match',
                    ['get', 'osm_point'],
                    'presente',
                    OSM_STATUS_COLORS.presente,
                    'a_completer',
                    OSM_STATUS_COLORS.a_completer,
                    'a_corriger',
                    OSM_STATUS_COLORS.a_corriger,
                    'autre_section',
                    OSM_STATUS_COLORS.autre_section,
                    'doublon_osm',
                    OSM_STATUS_COLORS.doublon_osm,
                    '#fff',
                ]}
                strokeWidth={[
                    'case',
                    ['==', ['get', 'osm_point'], 'presente'],
                    PRESENT_STROKE_WIDTH,
                    ['match', ['get', 'osm_type'], ['way', 'relation'], 3, 'node', 2, 1],
                ]}
                opacity={[
                    'case',
                    ['==', ['get', 'osm_point'], 'presente'],
                    PRESENT_FILL_OPACITY,
                    1,
                ]}
            />
            <AddressPoints
                id={UNMATCHED_ADDRESSES_ID}
                color={MATCHED_ADDRESS_COLORS.unmatched}
                addresses={showUnmatched ? unmatched : undefined}
                radius={UNMATCHED_POINT_RADIUS}
                label="etiquette"
            />
        </>
    );
};

export default MatchedAddresses;
