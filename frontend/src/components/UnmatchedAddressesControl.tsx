import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';

type Props = {
    /** Whether the property registry addresses not combined yet are shown */
    shown: boolean;
    onChange: (shown: boolean) => void;
};

/**
 * Toggle button (top right of the map) showing or hiding the property registry addresses not combined yet, in
 * dark red, in the address validation. Must be rendered as a child of `Map` (react-map-gl).
 */
const UnmatchedAddressesControl: React.FC<Props> = ({ shown, onChange }) => {
    const { t } = useTranslation();
    const control = useControl(() => new PortalControl('unmatched-addresses-control'), {
        position: 'top-right',
    });
    const title = shown ? t('unmatchedAddressesControl.hide') : t('unmatchedAddressesControl.show');
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            variant={shown ? 'brand' : 'neutral'}
            title={title}
            onClick={() => onChange(!shown)}
        >
            <WaIcon name="location-dot" label={title} />
        </WaButton>,
        control.container
    );
};

export default UnmatchedAddressesControl;
