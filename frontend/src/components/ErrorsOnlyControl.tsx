import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';
import WaIcon from '@awesome.me/webawesome/dist/react/icon/index.js';

import { PortalControl } from '../map/PortalControl.js';

type Props = {
    /** Whether only the streets to correct are shown */
    errorsOnly: boolean;
    onChange: (errorsOnly: boolean) => void;
};

/**
 * Toggle button (top right of the map) showing only the streets to correct: the OSM streets differing from
 * RQRR, in red, and the RQRR road segments under them.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const ErrorsOnlyControl: React.FC<Props> = ({ errorsOnly, onChange }) => {
    const control = useControl(() => new PortalControl('errors-only-control'), {
        position: 'top-right',
    });
    const title = errorsOnly
        ? 'Afficher toutes les rues'
        : 'Afficher seulement les erreurs (rues à corriger)';
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            variant={errorsOnly ? 'brand' : 'neutral'}
            title={title}
            onClick={() => onChange(!errorsOnly)}
        >
            <WaIcon name="triangle-exclamation" label={title} />
        </WaButton>,
        control.container
    );
};

export default ErrorsOnlyControl;
