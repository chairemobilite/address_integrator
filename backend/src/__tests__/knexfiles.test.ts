import { describe, test, expect, beforeAll } from 'vitest';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { Knex } from 'knex';

const dbDirectory = path.join(path.dirname(fileURLToPath(import.meta.url)), '../db');
const sources = fs
    .readdirSync(dbDirectory)
    .filter((source) => fs.existsSync(path.join(dbDirectory, source, 'knexfile.ts')));

const configs = new Map<string, Knex.Config>();

beforeAll(async () => {
    // The knexfiles refuse to load without their schema: the schemas of .env.example are the defaults
    const envExample = fs.readFileSync(path.join(dbDirectory, '../../../.env.example'), 'utf8');
    for (const [, variable, schema] of envExample.matchAll(/^(DB_\w+_SCHEMA)=(\S+)$/gm)) {
        process.env[variable] ??= schema;
    }
    for (const source of sources) {
        const knexfile = await import(path.join(dbDirectory, source, 'knexfile.ts'));
        configs.set(source, knexfile.default.development);
    }
});

describe.each(sources)('knexfile of %s', (source) => {
    const migrationsDirectory = () =>
        path.join(dbDirectory, source, configs.get(source)!.migrations!.directory as string);

    test('migrations directory exists next to the knexfile', () => {
        expect(fs.existsSync(migrationsDirectory())).toBe(true);
    });

    test('migration files are named YYYY_NNN_description.ts', () => {
        const files = fs.readdirSync(migrationsDirectory());
        expect(files.filter((file) => !/^\d{4}_\d{3}_\w+\.ts$/.test(file))).toEqual([]);
    });
});

test('each source has its own knex migrations table', () => {
    const tableNames = [...configs.values()].map((config) => config.migrations!.tableName);
    expect(new Set(tableNames).size).toBe(tableNames.length);
});
