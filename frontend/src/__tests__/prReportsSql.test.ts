import { describe, expect, test } from 'vitest';
import type { Feature, Point } from 'geojson';

import { PR_TABLE_PLACEHOLDER, prReportsSql } from '../components/prReportsSql.js';

/** Property registry report of a unit moved on its OSM address at `[lon, lat]` */
const report = (idProvinc: string, coordinates: number[]): Feature<Point> => ({
    type: 'Feature',
    properties: { id_provinc: idProvinc, osm_id: 'node/1' },
    geometry: { type: 'Point', coordinates },
});

/** Comment at the start of the SQL update, with the number of units */
const header = (count: number) =>
    [
        '-- Rôle foncier corrigé de la Chaire Mobilité (pas celui du MAMH, aux centroïdes des terrains) :',
        `-- unités de la municipalité 1042 déplacées sur leur adresse OSM acceptée (${count}).`,
        `-- Remplacer ${PR_TABLE_PLACEHOLDER} par le schéma et la table du rôle foncier corrigé.`,
    ].join('\n');

describe('prReportsSql', () => {
    test.each<[string, Feature<Point>[], string]>([
        [
            'two units',
            [report('01042001', [-61.5550963, 47.6191119]), report('01042002', [-61.5, 47.6])],
            `${header(2)}
UPDATE ${PR_TABLE_PLACEHOLDER} AS pr
SET geog = ST_Point(v.lon, v.lat, 4326)::geography
FROM (VALUES
    ('01042001', -61.5550963, 47.6191119),
    ('01042002', -61.5, 47.6)
) AS v (id_provinc, lon, lat)
WHERE pr.id_provinc = v.id_provinc;
`,
        ],
        ['no reports', [], `${header(0)}\n`],
    ])('%s', (_, features, expected) => {
        expect(prReportsSql({ type: 'FeatureCollection', features }, 1042)).toBe(expected);
    });

    test('rejects an id_provinc that is not only digits', () => {
        const features = [report('0104 OR 1=1', [-61.5, 47.6])];
        expect(() => prReportsSql({ type: 'FeatureCollection', features }, 1042)).toThrow(
            'Invalid id_provinc'
        );
    });
});
