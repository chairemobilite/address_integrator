import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

if (!process.env.DB_OPENSTREETMAP_SCHEMA) {
    throw new Error('DB_OPENSTREETMAP_SCHEMA is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;
const osmSchema = process.env.DB_OPENSTREETMAP_SCHEMA;
const viewName = 'osm_street_names_by_municipality_code';

/**
 * Street names view by municipality code (see 2025_004_createStreetNamesView), with the name of each
 * street given by `nameSql`
 * @param knex Knex instance
 * @param nameSql SQL expression of the street name
 */
export const createView = (knex: Knex, nameSql: string): Knex.Raw =>
    knex.raw(`
        CREATE OR REPLACE VIEW "${osmSchema}"."${viewName}" AS
        WITH street_alt_names AS (
            SELECT
                id,
                osm_id,
                municipality_code,
                ${nameSql} AS name,
                CASE
                    WHEN alt_name IS NULL THEN ARRAY[]::text[]
                    ELSE regexp_split_to_array(alt_name, E';\\\\s*')
                END AS split_alt_names
            FROM "${osmSchema}"."${streetsTableName}"
            WHERE
                municipality_code IS NOT NULL
                AND ${nameSql} IS NOT NULL
                AND ${nameSql} != ''
        ),
        alt_names_unnested AS (
            SELECT
                municipality_code,
                name,
                id,
                osm_id,
                unnest(split_alt_names) AS alt_name
            FROM street_alt_names
            WHERE array_length(split_alt_names, 1) > 0
        ),
        alt_names_filtered AS (
            SELECT
                municipality_code,
                name,
                array_agg(DISTINCT alt_name) AS alt_names
            FROM alt_names_unnested
            WHERE alt_name != ''
            GROUP BY municipality_code, name
        )
        SELECT
            s.municipality_code,
            s.name AS street_name,
            array_agg(s.osm_id) AS osm_ids,
            COALESCE(a.alt_names, ARRAY[]::text[]) AS alt_names
        FROM street_alt_names s
        LEFT JOIN alt_names_filtered a ON s.municipality_code = a.municipality_code AND s.name = a.name
        GROUP BY s.municipality_code, s.name, a.alt_names
        ORDER BY s.municipality_code, s.name;
    `);

/**
 * The street name is the `ref_name` when present, with the discriminator of the streets with the same
 * name in a merged municipality (e.g. `Chemin du Phare (Havre-Aubert)`), otherwise the `name`, as in
 * the comparison with RQRR (see rust/backend/src/db/rqrr/osm_mismatches.rs)
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    // Same type as `name`, the view used by `osm_addresses` cannot change its column types
    await createView(knex, "COALESCE(NULLIF(ref_name, ''), name)::varchar(255)");
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await createView(knex, 'name');
};
