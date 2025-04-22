#!/usr/bin/env node

import { Command } from 'commander';
import chalk from 'chalk';
import '../dotenv.config.js';
import { ImportQuebecOdonymsOptions, main } from './importQuebecOdonyms.js';

/* eslint-disable no-console */

const program = new Command();

program
    .name('import-quebec-odonyms')
    .description('Import Quebec odonyms data from CSV files into the database')
    .version('1.0.0')
    .requiredOption('-o, --official-file <path>', 'Path to the official odonyms CSV file')
    .requiredOption(
        '-d, --desofficialized-file <path>',
        'Path to the desofficialized odonyms CSV file'
    )
    .option('-b, --batch-size <number>', 'Number of records to insert in a batch', '1000')
    .option(
        '--official-table <name>',
        'Table name for official odonyms',
        process.env.DB_QUEBEC_ODONYMS_OFFICIAL_TABLE || 'quebec_official_odonyms'
    )
    .option(
        '--desofficialized-table <name>',
        'Table name for desofficialized odonyms',
        process.env.DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE || 'quebec_desofficialized_odonyms'
    )
    .option('--dry-run', 'Run without inserting data into the database', false)
    .option('--truncate', 'Truncate the table before inserting data', false)
    .parse(process.argv);

const options = program.opts() as ImportQuebecOdonymsOptions;

main(options)
    .then(() => {
        process.exit(0);
    })
    .catch((error) => {
        console.error(chalk.red('Unhandled error:'), error);
        process.exit(1);
    });
