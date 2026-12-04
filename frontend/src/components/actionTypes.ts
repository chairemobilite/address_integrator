/**
 * Types of the actions timed by hand (see `ActionTimer`), saved as is: a type can be added, never renamed, its
 * timings being saved with it. Their labels are the `actionTypes` translations.
 */
export const ACTION_TYPES = [
    'osm_street_name',
    'osm_geometry',
    'source_report',
    'osm_address_add',
    'address_validation',
] as const;

/**
 * Duration in seconds and in minutes and seconds, e.g. `125 s (2:05)`
 * @param seconds Duration in whole seconds, not negative
 */
export const formatDuration = (seconds: number): string =>
    `${seconds} s (${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')})`;
