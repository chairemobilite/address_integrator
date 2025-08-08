import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE is not set');
}
if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

const tableName = process.env.DB_PROPERTY_REGISTRY_TABLE;
const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;

// Define the onUpdateTrigger function directly in this file
const onUpdateTrigger = function (table: string): string {
    return `
  CREATE TRIGGER ${table}_updated_at
  BEFORE UPDATE ON ${table}
  FOR EACH ROW
  EXECUTE PROCEDURE on_update_timestamp();
`;
};

export const up = async function (knex: Knex): Promise<void> {
    // Create main property_registry table
    // Only create if it doesn't exist (PR schema is setup separately in production)
    const mainTableExists = await knex.schema.hasTable(tableName);
    if (!mainTableExists) {
        await knex.schema.createTable(tableName, (table) => {
            table.string('id_provinc', 23).primary().comment('rol_unite_p.ID_PROVINC');
            table.specificType('geog', 'geography(Point, 4326)').comment('rol_unite_p.shape');
            table.boolean('is_new').comment('is the entry new for this year');
            table.smallint('date_entree').comment('rol_unite_p.DATE_ENTREE');
            table.smallint('anrole').comment('b05ex1_b05v_unite_evaln.ANROLE');
            table
                .smallint('code_utilisation')
                .comment('See lookup, b05ex1_b05v_unite_evaln.RL0105A');
            table.string('code_mun', 5).comment('rol_unite_p.CODE_MUN');
            table.integer('code_int').comment('rol_unite_p.CODE_MUN as integer');
            table.decimal('land_width_m', 8, 2).comment('b05ex1_b05v_unite_evaln.RL0301A');
            table.decimal('land_area_sq_m', 15, 2).comment('b05ex1_b05v_unite_evaln.RL0302A');
            table.smallint('building_levels').comment('b05ex1_b05v_unite_evaln.RL0306A');
            table.smallint('building_start_date').comment('b05ex1_b05v_unite_evaln.RL0307A');
            table
                .boolean('building_start_date_is_estimated')
                .comment('E ou R, b05ex1_b05v_unite_evaln.RL0307B');
            table
                .decimal('building_levels_area_sq_m', 8, 1)
                .comment('b05ex1_b05v_unite_evaln.RL0308A');
            table
                .smallint('code_lien_physique')
                .comment('See lookup, b05ex1_b05v_unite_evaln.RL0309A');
            table.smallint('building_flats').comment('b05ex1_b05v_unite_evaln.RL0311A');
            table.smallint('building_rental_rooms').comment('b05ex1_b05v_unite_evaln.RL0312A');
            table.smallint('building_non_flats_spaces').comment('b05ex1_b05v_unite_evaln.RL0313A');
            table.bigint('value_land').comment('b05ex1_b05v_unite_evaln.RL0402A');
            table.bigint('value_building').comment('b05ex1_b05v_unite_evaln.RL0403A');
            table.bigint('value_total').comment('b05ex1_b05v_unite_evaln.RL0404A');
            table.boolean('geog_changed_entrance_aligned');
            table.bigint('geog_changed_entrance_aligned_distance_m');
            table.boolean('value_changed');
            table.string('postal_code', 12);
            table.boolean('non_contiguous_addresses');
            table.specificType('addresses', 'varchar[]');
            table.string('addresses_text');
            table.string('code_utilisation_description');
            table.integer('count_addresses');
            table.bigint('mat18_building_id');
            table.integer('mat18_local_id');
            table.integer('count_locals_in_building');
            table.integer('count_flats_in_building');
            table.boolean('geog_approximate');
            table.integer('geog_approximate_max_error_distance_m');
            table.string('geog_approximate_note');
            table.integer('addresses_count');
            table.boolean('is_in_od_montreal');
            table.boolean('is_ignored');
            table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
            table.timestamp('updated_at');

            // Indexes
            table.index('geog', 'property_registry_geog_idx', 'GIST');
            table.index(
                'geog_changed_entrance_aligned',
                'property_registry_geog_changed_entrance_aligned_idx'
            );
            table.index('mat18_building_id', 'property_registry_mat18_building_id_idx');
            table.index('code_utilisation', 'property_registry_code_utilisation_idx');
            table.index('code_mun', 'property_registry_code_mun_idx');
            table.index('code_int', 'property_registry_code_int_idx');
            table.index('is_ignored', 'property_registry_is_ignored_idx');
            table.index('is_in_od_montreal', 'property_registry_is_in_od_montreal_idx');
        });
    }

    // Create role_foncier_adresses table
    // Only create if it doesn't exist (PR schema is setup separately in production)
    const addressesTableExists = await knex.schema.hasTable(addressesTableName);
    if (!addressesTableExists) {
        await knex.schema.createTable(addressesTableName, (table) => {
            table.increments('id').primary();
            table.string('id_provinc', 23).notNullable().comment('rol_unite_p.ID_PROVINC');
            table.string('code_mun').comment('rol_unite_p.CODE_MUN');
            table.integer('code_int').comment('rol_unite_p.CODE_MUN as integer');
            table.string('postal_code');
            table
                .integer('address_civic_number_start')
                .comment('b05ex1_b05v_adr_unite_evaln.RL0101A');
            table
                .string('address_civic_letter_start')
                .comment('b05ex1_b05v_adr_unite_evaln.RL0101B');
            table
                .integer('address_civic_number_end')
                .comment('b05ex1_b05v_adr_unite_evaln.RL0101C');
            table.string('address_civic_letter_end').comment('b05ex1_b05v_adr_unite_evaln.RL0101D');
            table
                .string('code_generique_adresse')
                .comment('See lookup, b05ex1_b05v_adr_unite_evaln.RL0101E');
            table
                .string('code_lien_adresse')
                .comment('See lookup, b05ex1_b05v_adr_unite_evaln.RL0101F');
            table.string('address_street_name').comment('b05ex1_b05v_adr_unite_evaln.RL0101G');
            table
                .string('code_orientation_adresse')
                .comment('See lookup, b05ex1_b05v_adr_unite_evaln.RL0101H');
            table.string('address_app_number').comment('b05ex1_b05v_adr_unite_evaln.RL0101I');
            table.string('address_complement').comment('b05ex1_b05v_adr_unite_evaln.RL0101J');
            table
                .boolean('value_changed')
                .comment(
                    'true means any other value than geog is different from previous landrole year'
                );
            table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
            table.timestamp('updated_at');

            // Indexes
            table.index('id_provinc', 'property_registry_addresses_id_provinc_idx');
            table.index('code_mun', 'property_registry_addresses_code_mun_idx');
            table.index('code_int', 'property_registry_addresses_code_int_idx');
        });
    }

    // Add update triggers (only if tables were created)
    if (!mainTableExists) {
        await knex.raw(onUpdateTrigger(tableName));
    }
    if (!addressesTableExists) {
        await knex.raw(onUpdateTrigger(addressesTableName));
    }
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(addressesTableName);
    await knex.schema.dropTableIfExists(tableName);
};
