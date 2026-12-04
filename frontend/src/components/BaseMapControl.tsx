import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';
import WaDropdown from '@awesome.me/webawesome/dist/react/dropdown/index.js';
import WaDropdownItem from '@awesome.me/webawesome/dist/react/dropdown-item/index.js';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';
import type WaDropdownItemElement from '@awesome.me/webawesome/dist/components/dropdown-item/dropdown-item.js';

import { BASE_MAP_LAYERS, isAvailableAtZoom } from '../config/baseMapLayers.js';
import { PortalControl } from '../map/PortalControl.js';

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
    const { t } = useTranslation();
    const control = useControl(() => new PortalControl('base-map-control'), {
        position: 'top-right',
    });

    return createPortal(
        <WaDropdown
            placement="bottom-end"
            onWaSelect={(e) => onChange((e.detail.item as WaDropdownItemElement).value)}
        >
            <WaButton
                slot="trigger"
                size="s"
                appearance="filled-outlined"
                title={t('baseMapControl.title')}
            >
                <WaIcon name="gear" label={t('baseMapControl.title')} />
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
                        {t(`baseMapControl.layerNames.${layer.shortname}`, {
                            defaultValue: layer.name,
                        })}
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
