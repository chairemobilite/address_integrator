import { Knex } from 'knex';
import { createView } from './2026_009_streetNamesViewRefName.js';

/**
 * The street name is the `official_name` when present, e.g. the RQRR odonym with the discriminator of
 * the streets with the same name in a merged municipality (`Chemin du Phare (Havre-Aubert)`), otherwise
 * the `name`, as in the comparison with RQRR (see rust/backend/src/db/rqrr/osm_mismatches.rs)
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    // Same type as `name`, the view used by `osm_addresses` cannot change its column types
    await createView(knex, "COALESCE(NULLIF(official_name, ''), name)::varchar(255)");
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await createView(knex, "COALESCE(NULLIF(ref_name, ''), name)::varchar(255)");
};
