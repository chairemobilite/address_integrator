import express, { Request, Response } from 'express';
import { db } from '../db/statCanOda/connection.js';
import { DbPropertyRegistryRecordGeogAsPoint } from 'shared/src/types/propertyRegistry.js';
import { fromDbAsPoint } from '../mappers/propertyRegistryMapper.js';

const router = express.Router();

// Cast the router.get method to any to bypass type checking

(router.get as any)('/:id_provinc', async (req: Request, res: Response) => {
    try {
        const result = await db('all_no_filter')
            .withSchema(process.env.DB_PROPERTY_REGISTRY_SCHEMA as string)
            .select('*', db.raw('ST_AsGeoJSON(geog)::json as geog'))
            .where('id_provinc', req.params.id_provinc)
            .first();

        if (!result) {
            return res.status(404).json({ error: 'PropertyRegistry record not found' });
        }
        const dbPropertyRegistry = result as DbPropertyRegistryRecordGeogAsPoint;
        const propertyRegistry = fromDbAsPoint(dbPropertyRegistry);
        res.json(propertyRegistry);
    } catch (error) {
        /* eslint-disable no-console */
        console.error('Database error:', error);
        /* eslint-enable no-console */
        res.status(500).json({ error: 'Internal server error' });
    }
});

(router.get as any)(
    '/around/:radiusMeters/:lon/:lat/:_idProvinc?',
    async (req: Request, res: Response) => {
        try {
            const { radiusMeters, lon, lat, _idProvinc } = req.params;
            const radius = parseInt(radiusMeters);
            const longitude = parseFloat(lon);
            const latitude = parseFloat(lat);
            const idProvinc = _idProvinc ? _idProvinc.toString() : undefined;

            if (isNaN(radius) || isNaN(longitude) || isNaN(latitude)) {
                return res.status(400).json({ error: 'Invalid parameters' });
            }
            const results = idProvinc
                ? await db('all_no_filter')
                      .withSchema(process.env.DB_PROPERTY_REGISTRY_SCHEMA as string)
                      .select('*', db.raw('ST_AsGeoJSON(geog)::json as geog'))
                      .where('id_provinc', idProvinc)
                      .orWhereRaw(
                          'ST_DWithin(geog::geography, ST_SetSRID(ST_MakePoint(?, ?), 4326)::geography, ?)',
                          [longitude, latitude, radius]
                      )
                : await db('all_no_filter')
                      .withSchema(process.env.DB_PROPERTY_REGISTRY_SCHEMA as string)
                      .select('*', db.raw('ST_AsGeoJSON(geog)::json as geog'))
                      .whereRaw(
                          'ST_DWithin(geog::geography, ST_SetSRID(ST_MakePoint(?, ?), 4326)::geography, ?)',
                          [longitude, latitude, radius]
                      );

            const propertyRegistries = results.map((result: DbPropertyRegistryRecordGeogAsPoint) =>
                fromDbAsPoint(result)
            );

            res.json(propertyRegistries);
        } catch (error) {
            /* eslint-disable no-console */
            console.error('Database error:', error);
            /* eslint-enable no-console */
            res.status(500).json({ error: 'Internal server error' });
        }
    }
);

export default router;
