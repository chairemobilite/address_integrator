// src/utils/osmApi.ts
import axios from 'axios';

type OsmTags = {
    [key: string]: string;
};

type OsmElement = {
    type: 'node' | 'way' | 'relation';
    id: number;
    lat?: number;
    lon?: number;
    center?: {
        lat: number;
        lon: number;
    };
    tags?: OsmTags;
};

type OsmResponse = {
    elements: OsmElement[];
};

export type OsmElementData = {
    type: 'node' | 'way' | 'relation';
    id: number;
    lat: number;
    lon: number;
    name?: string;
    tags: OsmTags;
    isNode: boolean;
};

export const fetchOsmData = async (osmId: string): Promise<OsmElementData | null> => {
    try {
        const [type, idStr] = osmId.split('/');
        const id = parseInt(idStr);

        if (!type || !id || !['node', 'way', 'relation'].includes(type)) {
            throw new Error('Invalid OSM ID format');
        }

        // Get both center and tags with a single query
        const query = `
            [out:json];
            ${type}(${id});
            out center tags;
        `;

        const response = await axios.post<OsmResponse>(
            'https://overpass-api.de/api/interpreter',
            query,
            { headers: { 'Content-Type': 'text/plain' } }
        );

        if (!response.data.elements?.[0]) {
            return null;
        }

        const element = response.data.elements[0];
        const isNode = type === 'node';

        return {
            type: type as 'node' | 'way' | 'relation',
            id: element.id,
            lat: isNode ? element.lat! : element.center!.lat,
            lon: isNode ? element.lon! : element.center!.lon,
            name: element.tags?.name,
            tags: element.tags || {},
            isNode,
        };
    } catch (error) {
        /* eslint-disable no-console */
        console.error('Error fetching OSM data:', error);
        /* eslint-enable no-console */
        return null;
    }
};
