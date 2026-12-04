import React from 'react';
import { createPortal } from 'react-dom';
import { useControl } from 'react-map-gl/maplibre';
import { useTranslation } from 'react-i18next';
import WaButton from '@awesome.me/webawesome/dist/react/button/index.js';

import { PortalControl } from '../map/PortalControl.js';

/**
 * Button (top right of the map) switching the language of the interface between French and English, showing the
 * abbreviation of the other language.
 * Must be rendered as a child of `Map` (react-map-gl).
 */
const LanguageControl: React.FC = () => {
    const { t, i18n } = useTranslation();
    const control = useControl(() => new PortalControl('language-control'), {
        position: 'top-right',
    });
    const other = i18n.language === 'fr' ? 'en' : 'fr';
    return createPortal(
        <WaButton
            size="s"
            appearance="filled-outlined"
            title={t('languageControl.switch')}
            onClick={() => i18n.changeLanguage(other)}
        >
            {other.toUpperCase()}
        </WaButton>,
        control.container
    );
};

export default LanguageControl;
