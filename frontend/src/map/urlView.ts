/** Map view kept in the URL path, as `/latitude/longitude/zoom` */
export type UrlView = { latitude: number; longitude: number; zoom: number };

/**
 * Map view of a URL path `/latitude/longitude/zoom`, undefined when the path is not a valid view
 * @param pathname URL path, e.g. `window.location.pathname`
 */
export const parseUrlView = (pathname: string): UrlView | undefined => {
    const parts = pathname.split('/').filter((part) => part !== '');
    if (parts.length !== 3) {
        return undefined;
    }
    const [latitude, longitude, zoom] = parts.map(Number);
    const valid = Math.abs(latitude) <= 90 && Math.abs(longitude) <= 180 && zoom >= 0 && zoom <= 24;
    return valid ? { latitude, longitude, zoom } : undefined;
};

/**
 * URL path of a map view, rounded to about a meter
 * @param view Map view
 */
export const formatUrlView = ({ latitude, longitude, zoom }: UrlView): string =>
    `/${latitude.toFixed(5)}/${longitude.toFixed(5)}/${zoom.toFixed(2)}`;
