#!/usr/bin/env node

import { Command } from 'commander';
import chalk from 'chalk';
import '../dotenv.config.js';
import { ImportStatCanOdaOptions, main } from './importStatCanOda.js';

/* eslint-disable no-console */

const program = new Command();

program
    .name('import-statcan-oda')
    .description('Import StatCanOda data from a CSV file and save it to the database')
    .version('1.0.0')
    .requiredOption('-f, --file <path>', 'Path to the CSV file')
    .option('-b, --batch-size <number>', 'Number of records to insert in a batch', '1000')
    .option('-d, --truncate', 'Truncate the table before inserting data', false)
    .option(
        '-t, --table <name>',
        'Table name to insert data into',
        process.env.DB_STAT_CAN_ODA_TABLE || 'statistics_canada_oda'
    )
    .option('--dry-run', 'Run without inserting data into the database', false)
    .parse(process.argv);

const options = program.opts() as ImportStatCanOdaOptions;

main(options)
    .then(() => {
        process.exit(0);
    })
    .catch((error) => {
        console.error(chalk.red('Unhandled error:'), error);
        process.exit(1);
    });
