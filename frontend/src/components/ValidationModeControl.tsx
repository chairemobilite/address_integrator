import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';

/** What is validated: the street names or the addresses, each with its side panels */
export type ValidationMode = 'streets' | 'addresses';

type Props = {
    mode: ValidationMode;
    onChange: (mode: ValidationMode) => void;
};

/**
 * Button (top right of the map) switching between the validation of the street names and of the
 * addresses, showing the icon of the other mode.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const ValidationModeControl: React.FC<Props> = ({ mode, onChange }) => {
    const { t } = useTranslation();
    const control = useControl(() => new PortalControl('validation-mode-control'), {
        position: 'top-right',
    });
    const title =
        mode === 'streets'
            ? t('validationModeControl.validateAddresses')
            : t('validationModeControl.validateStreets');
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            title={title}
            onClick={() => onChange(mode === 'streets' ? 'addresses' : 'streets')}
        >
            <WaIcon name={mode === 'streets' ? 'house' : 'road'} label={title} />
        </WaButton>,
        control.container
    );
};

export default ValidationModeControl;
