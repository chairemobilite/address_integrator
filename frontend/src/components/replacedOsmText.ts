import i18n from '../i18n.js';
import type { ReplacedOsm } from './OsmDownloadControl.js';

/**
 * Text of the OSM data downloaded for a municipality: its numbers of streets, addresses and buildings, without those
 * not downloaded, and its municipality code
 */
export const replacedOsmText = ({
    municipalityCode,
    streets,
    addresses,
    buildings,
}: ReplacedOsm): string => {
    const counts = [
        streets !== undefined && i18n.t('replacedOsmText.streets', { count: streets }),
        i18n.t('replacedOsmText.addresses', { count: addresses }),
        buildings !== undefined && i18n.t('replacedOsmText.buildings', { count: buildings }),
    ].filter((count) => count !== false);
    return `${counts.join(', ')} (${municipalityCode})`;
};
