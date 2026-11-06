import type { FeatureCollection, Point } from 'geojson';

/** Schema-qualified table of the corrected property registry in the SQL update, to replace before running it */
export const PR_TABLE_PLACEHOLDER = 'schema_du_role.table_du_role';

/**
 * Single SQL update moving the units of the corrected property registry of the Chaire Mobilité (not the MAMH one,
 * whose points are at the centroid of the lot) on their accepted OSM address, from the property registry reports
 * (`get_pr_reports_geojson` in pr_reports.rs): its `geog` gets the point of each report, by `id_provinc`
 * @param reports Property registry reports of a municipality
 * @param municipalityCode Code of the municipality, in the comment of the update
 * @returns The SQL update, a comment only without reports
 * @throws Error when an `id_provinc` is not only digits
 */
export const prReportsSql = (
    reports: FeatureCollection<Point>,
    municipalityCode: number
): string => {
    const header = [
        '-- Rôle foncier corrigé de la Chaire Mobilité (pas celui du MAMH, aux centroïdes des terrains) :',
        `-- unités de la municipalité ${municipalityCode} déplacées sur leur adresse OSM acceptée (${reports.features.length}).`,
        `-- Remplacer ${PR_TABLE_PLACEHOLDER} par le schéma et la table du rôle foncier corrigé.`,
    ].join('\n');
    if (!reports.features.length) {
        return `${header}\n`;
    }
    const values = reports.features
        .map(({ properties, geometry }) => {
            // An id_provinc has only digits: anything else is not put in the SQL text
            const id = String(properties?.id_provinc);
            if (!/^\d+$/.test(id)) {
                throw new Error(`Invalid id_provinc in the property registry reports: ${id}`);
            }
            const [lon, lat] = geometry.coordinates;
            return `    ('${id}', ${Number(lon)}, ${Number(lat)})`;
        })
        .join(',\n');
    return `${header}
UPDATE ${PR_TABLE_PLACEHOLDER} AS pr
SET geog = ST_Point(v.lon, v.lat, 4326)::geography
FROM (VALUES
${values}
) AS v (id_provinc, lon, lat)
WHERE pr.id_provinc = v.id_provinc;
`;
};
