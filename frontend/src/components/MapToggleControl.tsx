import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';

type Props = {
    /** CSS class of the control */
    className: string;
    /** Font Awesome name of the icon of the button */
    icon: string;
    /** What a click does, shown on hover */
    title: string;
    active: boolean;
    onChange: (active: boolean) => void;
};

/** Toggle button at the top right of the map. Must be rendered as a child of `Map` (react-map-gl). */
const MapToggleControl: React.FC<Props> = ({ className, icon, title, active, onChange }) => {
    const control = useControl(() => new PortalControl(className), { position: 'top-right' });
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            variant={active ? 'brand' : 'neutral'}
            title={title}
            onClick={() => onChange(!active)}
        >
            <WaIcon name={icon} label={title} />
        </WaButton>,
        control.container
    );
};

export default MapToggleControl;
