import React from 'react';
import { Popup } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';

/** Base URL of the OSM editor, opened with `#map=zoom/lat/lon` (same format as the Rust CLI links) */
const OSM_EDITOR_URL: string | undefined = import.meta.env.EDIT_OSM_IN_ID_EDITOR_URL;
const OSM_EDITOR_ZOOM = 20;

type Props = {
    longitude: number;
    latitude: number;
    /**
     * Changes offered when the street under the point is one of several selected streets. Not grouped yet:
     * `onGroup` makes them a group, with the action saved on the selected street for all of them. Grouped:
     * `onRemove` removes the street under the point from the group with this action, `onDelete` removes this
     * action from all of them.
     */
    groupChanges?: { onGroup: () => void } | { onRemove: () => void; onDelete: () => void };
    onClose: () => void;
};

/**
 * Menu at a point of the map: external links, and the changes of the group of selected streets when the street
 * under the point is one of them. Must be a child of the react-map-gl `Map`.
 */
const MapContextMenu: React.FC<Props> = ({ longitude, latitude, groupChanges, onClose }) => {
    const { t } = useTranslation();
    const groupEntries =
        groupChanges === undefined
            ? []
            : 'onGroup' in groupChanges
              ? [
                    {
                        label: t('mapContextMenu.group'),
                        change: groupChanges.onGroup,
                    },
                ]
              : [
                    { label: t('mapContextMenu.removeFromGroup'), change: groupChanges.onRemove },
                    {
                        label: t('mapContextMenu.deleteGroup'),
                        change: groupChanges.onDelete,
                    },
                ];
    const links = [
        {
            label: t('mapContextMenu.streetView'),
            url: `https://www.google.com/maps/@?api=1&map_action=pano&viewpoint=${latitude},${longitude}`,
        },
    ];
    if (OSM_EDITOR_URL) {
        links.push({
            label: t('mapContextMenu.osmEditor'),
            url: `${OSM_EDITOR_URL}#map=${OSM_EDITOR_ZOOM}/${latitude}/${longitude}`,
        });
    }
    return (
        <Popup
            longitude={longitude}
            latitude={latitude}
            closeButton={false}
            anchor="top-left"
            // As wide as its longest entry, which wraps only when wider than the map
            maxWidth="none"
            onClose={onClose}
        >
            <ul className="map-context-menu">
                {groupEntries.map(({ label, change }) => (
                    <li key={label}>
                        <a
                            href="#"
                            onClick={(e) => {
                                e.preventDefault();
                                change();
                                onClose();
                            }}
                        >
                            {label}
                        </a>
                    </li>
                ))}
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
