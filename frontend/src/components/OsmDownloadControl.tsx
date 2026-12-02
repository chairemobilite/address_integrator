import React from 'react';
import { createPortal } from 'react-dom';
import { useControl, useMap } from 'react-map-gl/maplibre';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';
import { request } from '../socket.js';

/** Largest map area, in square degrees, accepted by the OSM API map call used by the bounds download */
const MAX_BOUNDS_AREA = 0.25;

/** Numbers of OSM streets, address records and buildings downloaded for a municipality, see `ReplacedOsm` in
 * replace_osm.rs */
export type ReplacedOsm = {
    municipalityCode: number;
    /** Absent when the streets are not downloaded */
    streets?: number;
    addresses: number;
    /** Absent when the buildings are not downloaded */
    buildings?: number;
};

type Props = {
    municipalityCodes: number[];
    onDownloaded: (replaced: ReplacedOsm[]) => void;
    onError: (message: string) => void;
};

/**
 * Button (top right of the map) downloading the OpenStreetMap streets, addresses and buildings of the selected
 * municipalities from Overpass. Each download replaces the OSM data of these municipalities in the database.
 * The second button downloads only their addresses from Overpass, without their streets and buildings.
 * The third button, shown when the map is zoomed in enough, downloads only the OSM data within the map bounds
 * from the main OSM API: real-time, while the Overpass server can be updated only daily, and for when Overpass
 * times out or limits the requests.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const OsmDownloadControl: React.FC<Props> = ({ municipalityCodes, onDownloaded, onError }) => {
    const control = useControl(() => new PortalControl('osm-streets-download-control'), {
        position: 'top-right',
    });
    const { current: map } = useMap();
    // Event of the download in progress, to spin only its button
    const [downloading, setDownloading] = React.useState<string | null>(null);

    const download = (event: string, arg: unknown) => {
        setDownloading(event);
        request<ReplacedOsm[]>(event, arg)
            .then(onDownloaded)
            .catch((e: Error) => onError(e.message))
            .finally(() => setDownloading(null));
    };

    const [smallEnough, setSmallEnough] = React.useState(false);
    React.useEffect(() => {
        if (!map) {
            return;
        }
        const update = () => {
            const bounds = map.getBounds();
            setSmallEnough(
                (bounds.getEast() - bounds.getWest()) * (bounds.getNorth() - bounds.getSouth()) <=
                    MAX_BOUNDS_AREA
            );
        };
        update();
        map.on('moveend', update);
        return () => {
            map.off('moveend', update);
        };
    }, [map]);

    const downloadInBounds = () => {
        const bounds = map?.getBounds();
        if (bounds) {
            download('osm.replaceInBounds', {
                municipalityCodes,
                bounds: bounds.toArray().flat(),
            });
        }
    };

    const title =
        'Télécharger (ou retélécharger) les rues, adresses et bâtiments OSM des municipalités sélectionnées';
    const addressesTitle =
        'Télécharger (ou retélécharger) les adresses OSM des municipalités sélectionnées, sans les rues ni les bâtiments';
    const boundsTitle =
        'Télécharger (ou retélécharger) les rues, adresses, bâtiments et lieux (îles, lacs…) OSM visibles sur la carte (en temps réel)';
    const disabled = downloading !== null || municipalityCodes.length === 0;
    return createPortal(
        <>
            <WaButton
                size="s"
                appearance="filled-outlined"
                title={title}
                loading={downloading === 'osm.replace'}
                disabled={disabled}
                onClick={() => download('osm.replace', municipalityCodes)}
            >
                <WaIcon family="brands" name="openstreetmap" label="OpenStreetMap" />
                <WaIcon name="road" label={title} />
            </WaButton>
            <WaButton
                size="s"
                appearance="filled-outlined"
                title={addressesTitle}
                loading={downloading === 'osm.replaceAddresses'}
                disabled={disabled}
                onClick={() => download('osm.replaceAddresses', municipalityCodes)}
            >
                <WaIcon family="brands" name="openstreetmap" label="OpenStreetMap" />
                <WaIcon name="house" label={addressesTitle} />
            </WaButton>
            {smallEnough && (
                <WaButton
                    size="s"
                    appearance="filled-outlined"
                    title={boundsTitle}
                    loading={downloading === 'osm.replaceInBounds'}
                    disabled={disabled}
                    onClick={downloadInBounds}
                >
                    <WaIcon family="brands" name="openstreetmap" label="OpenStreetMap" />
                    <WaIcon name="crop-simple" label={boundsTitle} />
                </WaButton>
            )}
        </>,
        control.container
    );
};

export default OsmDownloadControl;
