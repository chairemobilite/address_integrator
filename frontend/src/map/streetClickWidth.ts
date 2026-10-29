import { widthByZoom } from './widthByZoom.js';

/**
 * Width of the invisible click layers of the RQRR road segments and OSM streets, wider than the lines and the
 * same for both sources, so that a click on overlapping streets finds both (see `StreetChoiceMenu`)
 */
export const STREET_CLICK_WIDTH = widthByZoom(4, 14);
