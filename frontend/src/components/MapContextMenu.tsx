import React from 'react';
import { Popup } from 'react-map-gl/maplibre';

/** Base URL of the OSM editor, opened with `#map=zoom/lat/lon` (same format as the Rust CLI links) */
const OSM_EDITOR_URL: string | undefined = import.meta.env.EDIT_OSM_IN_ID_EDITOR_URL;
const OSM_EDITOR_ZOOM = 20;

type Props = {
    longitude: number;
    latitude: number;
    onClose: () => void;
};

/** Menu of external links at a point of the map. Must be a child of the react-map-gl `Map`. */
const MapContextMenu: React.FC<Props> = ({ longitude, latitude, onClose }) => {
    const links = [
        {
            label: 'Ouvrir dans Google Street View',
            url: `https://www.google.com/maps/@?api=1&map_action=pano&viewpoint=${latitude},${longitude}`,
        },
    ];
    if (OSM_EDITOR_URL) {
        links.push({
            label: 'Ouvrir dans l’éditeur OSM',
            url: `${OSM_EDITOR_URL}#map=${OSM_EDITOR_ZOOM}/${latitude}/${longitude}`,
        });
    }
    return (
        <Popup
            longitude={longitude}
            latitude={latitude}
            closeButton={false}
            anchor="top-left"
            onClose={onClose}
        >
            <ul className="map-context-menu">
                {links.map(({ label, url }) => (
                    <li key={label}>
                        <a href={url} target="_blank" rel="noopener noreferrer" onClick={onClose}>
                            {label}
                        </a>
                    </li>
                ))}
            </ul>
        </Popup>
    );
};

export default MapContextMenu;
