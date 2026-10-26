import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';
import { request } from '../socket.js';

/** Number of OSM streets downloaded for a municipality, see `osm.replaceStreets` */
export type ReplacedStreets = { municipalityCode: number; streets: number };

type Props = {
    municipalityCodes: number[];
    onDownloaded: (replaced: ReplacedStreets[]) => void;
    onError: (message: string) => void;
};

/**
 * Button (top right of the map) downloading the OpenStreetMap streets of the selected municipalities from
 * Overpass. Each download replaces the OSM streets of these municipalities in the database.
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
    const [downloading, setDownloading] = React.useState(false);

    const download = () => {
        setDownloading(true);
        request<ReplacedStreets[]>('osm.replaceStreets', municipalityCodes)
            .then(onDownloaded)
            .catch((e: Error) => onError(e.message))
            .finally(() => setDownloading(false));
    };

    const title = 'Télécharger (ou retélécharger) les rues OSM des municipalités sélectionnées';
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            title={title}
            loading={downloading}
            disabled={downloading || municipalityCodes.length === 0}
            onClick={download}
        >
            <WaIcon family="brands" name="openstreetmap" label="OpenStreetMap" />
            <WaIcon name="road" label={title} />
        </WaButton>,
        control.container
    );
};

export default OsmStreetsDownloadControl;
