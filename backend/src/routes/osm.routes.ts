import express, { Request, Response } from 'express';
import fs from 'fs';
import { fetchOsmData } from './fetchOsmData.js';

if (!fs.existsSync('osm-data-cache')) {
    fs.mkdirSync('osm-data-cache');
}

const router = express.Router();

(router.get as any)('/:datatype/:osmId', async (req: Request, res: Response) => {
    try {
        const osmData = await fetchOsmData(req.params.datatype + '/' + req.params.osmId);

        if (!osmData) {
            return res.status(404).json({
                error: 'OSM object not found',
                requestedId: req.params.osmId,
            });
        }

        fs.writeFileSync(
            `osm-data-cache/${req.params.datatype}-${req.params.osmId}.json`,
            JSON.stringify(osmData, null, 2)
        );

        res.json({
            type: osmData.type,
            id: osmData.id,
            coordinates: {
                lat: osmData.lat,
                lon: osmData.lon,
                isNode: osmData.isNode,
            },
            name: osmData.name,
            tags: osmData.tags,
        });
    } catch (error) {
        /* eslint-disable no-console */
        console.error('Error:', error);
        /* eslint-enable no-console */
        res.status(500).json({
            error: 'Failed to fetch OSM data',
            message: error instanceof Error ? error.message : 'Unknown error',
        });
    }
});

export default router;
