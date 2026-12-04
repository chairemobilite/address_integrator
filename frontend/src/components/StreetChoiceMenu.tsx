import React from 'react';
import { Popup } from 'react-map-gl/maplibre';
import type { MapGeoJSONFeature } from 'maplibre-gl';

import i18n from '../i18n.js';
import { OSM_CLICK_LAYER } from './OsmStreets.js';

/** Street under a click: an OSM street or an RQRR road segment */
export type StreetChoice = { source: 'osm' | 'rqrr'; id: number; name: string };

/**
 * Name of the street, with both sides when they differ
 * @param left Name of the left side, or the only name
 * @param right Name of the right side
 */
const sidesName = (left: unknown, right: unknown): string =>
    [...new Set([left, right].filter((name) => typeof name === 'string' && name !== ''))].join(
        ' / '
    ) || i18n.t('streetChoiceMenu.noName');

/**
 * Streets under a click, once each, in the order of the features (OSM streets first, drawn on top)
 * @param features Features of the OSM streets and RQRR click layers under the click
 * @returns The streets with their source, id and name
 */
export const streetChoices = (features: MapGeoJSONFeature[]): StreetChoice[] => {
    const choices = new Map<string, StreetChoice>();
    features.forEach(({ id, layer, properties }) => {
        if (typeof id !== 'number') {
            return;
        }
        const isOsm = layer.id === OSM_CLICK_LAYER;
        const choice: StreetChoice = {
            source: isOsm ? 'osm' : 'rqrr',
            id,
            name: isOsm
                ? sidesName(properties.name ?? properties.name_left, properties.name_right)
                : sidesName(properties.odonyme_gauche, properties.odonyme_droite),
        };
        choices.set(`${choice.source}/${id}`, choice);
    });
    return [...choices.values()];
};

type Props = {
    longitude: number;
    latitude: number;
    choices: StreetChoice[];
    onChoose: (choice: StreetChoice) => void;
    onClose: () => void;
};

/**
 * Menu to choose one of the overlapping streets under a click, hard to click apart at low zoom.
 * Must be a child of the react-map-gl `Map`.
 */
const StreetChoiceMenu: React.FC<Props> = ({ longitude, latitude, choices, onChoose, onClose }) => (
    <Popup
        longitude={longitude}
        latitude={latitude}
        closeButton={false}
        anchor="top-left"
        onClose={onClose}
    >
        <ul className="map-context-menu">
            {choices.map((choice) => (
                <li key={`${choice.source}/${choice.id}`}>
                    <a
                        href="#"
                        onClick={(e) => {
                            e.preventDefault();
                            onChoose(choice);
                            onClose();
                        }}
                    >
                        {choice.source === 'osm' ? 'OSM' : 'RQRR'} · {choice.name}
                    </a>
                </li>
            ))}
        </ul>
    </Popup>
);

export default StreetChoiceMenu;
