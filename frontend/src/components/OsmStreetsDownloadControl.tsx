import React from 'react';
import { createPortal } from 'react-dom';
import { useControl, useMap } from 'react-map-gl/maplibre';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';
import { request } from '../socket.js';

/** Largest map area, in square degrees, accepted by the OSM API map call used by the bounds download */
const MAX_BOUNDS_AREA = 0.25;

/** Number of OSM streets downloaded for a municipality, see `osm.replaceStreets` */
export type ReplacedStreets = { municipalityCode: number; streets: number };

type Props = {
    municipalityCodes: number[];
    onDownloaded: (replaced: ReplacedStreets[]) => void;
    onError: (message: string) => void;
};

/**
 * Button (top right of the map) downloading the OpenStreetMap streets of the selected municipalities from
 * Overpass. Each download replaces the OSM streets of these municipalities in the database. The second
 * button, shown when the map is zoomed in enough, downloads only the streets within the map bounds from
 * the main OSM API, for when Overpass times out or limits the requests.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const OsmStreetsDownloadControl: React.FC<Props> = ({
    municipalityCodes,
    onDownloaded,
    onError,
}) => {
    const control = useControl(() => new PortalControl('osm-streets-download-control'), {
        position: 'top-right',
    });
    const { current: map } = useMap();
    // Event of the download in progress, to spin only its button
    const [downloading, setDownloading] = React.useState<string | null>(null);

    const download = (event: string, arg: unknown) => {
        setDownloading(event);
        request<ReplacedStreets[]>(event, arg)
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
            download('osm.replaceStreetsInBounds', {
                municipalityCodes,
                bounds: bounds.toArray().flat(),
            });
        }
    };

    const title = 'Télécharger (ou retélécharger) les rues OSM des municipalités sélectionnées';
    const boundsTitle = 'Télécharger (ou retélécharger) les rues OSM visibles sur la carte';
    const disabled = downloading !== null || municipalityCodes.length === 0;
    return createPortal(
        <>
            <WaButton
                size="s"
                appearance="filled-outlined"
                title={title}
                loading={downloading === 'osm.replaceStreets'}
                disabled={disabled}
                onClick={() => download('osm.replaceStreets', municipalityCodes)}
            >
                <WaIcon family="brands" name="openstreetmap" label="OpenStreetMap" />
                <WaIcon name="road" label={title} />
            </WaButton>
            {smallEnough && (
                <WaButton
                    size="s"
                    appearance="filled-outlined"
                    title={boundsTitle}
                    loading={downloading === 'osm.replaceStreetsInBounds'}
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

export default OsmStreetsDownloadControl;
