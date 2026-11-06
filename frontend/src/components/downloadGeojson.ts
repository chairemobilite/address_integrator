import type { FeatureCollection } from 'geojson';

import { request } from '../socket.js';

/**
 * Download a text as a file
 * @param text Content of the file
 * @param fileName Name of the downloaded file
 * @param type Media type of the file
 */
export const downloadText = (text: string, fileName: string, type: string): void => {
    const url = URL.createObjectURL(new Blob([text], { type }));
    const link = document.createElement('a');
    link.href = url;
    link.download = fileName;
    link.click();
    URL.revokeObjectURL(url);
};

/**
 * Download the GeoJSON returned by a socket event as a file, e.g. the reports to send to a ministry
 * @param event Socket event returning a FeatureCollection
 * @param data Data sent with the event
 * @param fileName Name of the downloaded file
 * @returns Promise rejected with the server error
 */
export const downloadGeojson = (event: string, data: unknown, fileName: string): Promise<void> =>
    request<FeatureCollection>(event, data).then((collection) =>
        downloadText(JSON.stringify(collection), fileName, 'application/geo+json')
    );
