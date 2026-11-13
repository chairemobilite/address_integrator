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
        streets !== undefined && `${streets} rues`,
        `${addresses} adresses`,
        buildings !== undefined && `${buildings} bâtiments`,
    ].filter((count) => count !== false);
    return `${counts.join(', ')} (${municipalityCode})`;
};
