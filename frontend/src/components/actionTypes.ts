/**
 * Types of the actions timed by hand (see `ActionTimer`), saved by their `value`: a type can be added, never
 * renamed, its timings being saved with it
 */
export const ACTION_TYPES: readonly { value: string; label: string }[] = [
    { value: 'osm_street_name', label: 'OSM : corriger nom de rue' },
    { value: 'osm_geometry', label: 'OSM : corriger géométrie' },
    { value: 'source_report', label: 'RQRR/RQA/PR : signalement' },
    { value: 'osm_address_add', label: 'OSM : ajout adresse' },
    { value: 'address_validation', label: 'Validation/correction adresse dans l’interface' },
];

/**
 * Duration in seconds and in minutes and seconds, e.g. `125 s (2:05)`
 * @param seconds Duration in whole seconds, not negative
 */
export const formatDuration = (seconds: number): string =>
    `${seconds} s (${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')})`;
