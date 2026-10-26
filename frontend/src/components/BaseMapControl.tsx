import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import type { IControl } from 'maplibre-gl';
import WaDropdown from '@awesome.me/webawesome/dist/react/dropdown/index.js';
import WaDropdownItem from '@awesome.me/webawesome/dist/react/dropdown-item/index.js';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';
import type WaDropdownItemElement from '@awesome.me/webawesome/dist/components/dropdown-item/dropdown-item.js';

import { BASE_MAP_LAYERS, isAvailableAtZoom } from '../config/baseMapLayers.js';

/** MapLibre IControl that only owns the container node; React renders the menu into it through a portal */
class PortalControl implements IControl {
    readonly container = document.createElement('div');

    onAdd(): HTMLElement {
        this.container.className = 'maplibregl-ctrl base-map-control';
        return this.container;
    }

    onRemove(): void {
        this.container.remove();
    }
}

type Props = {
    current: string;
    zoom: number;
    onChange: (shortname: string) => void;
};

/**
 * Basemap selection menu (gear button, top right of the map), adapted from Transition's
 * TransitionMapControlsMenu. Basemaps out of their zoom range are disabled.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const BaseMapControl: React.FC<Props> = ({ current, zoom, onChange }) => {
    const control = useControl(() => new PortalControl(), { position: 'top-right' });

    return createPortal(
        <WaDropdown
            placement="bottom-end"
            onWaSelect={(e) => onChange((e.detail.item as WaDropdownItemElement).value)}
        >
            <WaButton slot="trigger" size="s" appearance="filled-outlined" title="Fond de carte">
                <WaIcon name="gear" label="Fond de carte" />
            </WaButton>
            {BASE_MAP_LAYERS.map((layer) => {
                const available = isAvailableAtZoom(layer, zoom);
                return (
                    <WaDropdownItem
                        key={layer.shortname}
                        value={layer.shortname}
                        type="checkbox"
                        checked={layer.shortname === current}
                        disabled={!available}
                    >
                        {layer.name}
                        {!available && (
                            <small>
                                {' '}
                                (zoom {layer.minZoom}–{layer.maxZoom})
                            </small>
                        )}
                    </WaDropdownItem>
                );
            })}
        </WaDropdown>,
        control.container
    );
};

export default BaseMapControl;
