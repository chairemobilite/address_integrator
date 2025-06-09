import { Knex } from 'knex';
import { onUpdateTimestampFunction } from '../../utils/onUpdateTimestampFunction.js';

const dropOnUpdateTimestampFunction = 'DROP FUNCTION IF EXISTS on_update_timestamp()';

export const up = function (knex: Knex): Promise<void> {
    return knex.schema.raw(onUpdateTimestampFunction);
};

export const down = function (knex: Knex): Promise<void> {
    return knex.schema.raw(dropOnUpdateTimestampFunction);
};
