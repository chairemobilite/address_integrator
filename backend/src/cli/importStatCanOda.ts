import { execSync } from 'child_process';
import fs from 'fs';
import chalk from 'chalk';
import cliProgress from 'cli-progress';
import '../dotenv.config.js';
import { db } from '../db/statCanOda/connection.js';
import { readStreamStep } from '../utils/lineByLinePapaparse.js';
import { csvToDbAsText } from '../mappers/statCanOdaMapper.js';
import { StatCanOdaCsvRecord, DbStatCanOdaRecordGeogAsText } from 'shared/src/types/statCanOda.js';

/* eslint-disable no-console */

export type ImportStatCanOdaOptions = {
    file: string;
    batchSize: string;
    table: string;
    dryRun: boolean;
    truncate: boolean;
};

export async function main(options: ImportStatCanOdaOptions): Promise<void> {
    const filePath = options.file;
    const batchSize = parseInt(options.batchSize, 10);
    const tableName = options.table;
    const dryRun = options.dryRun;
    const truncate = options.truncate;
    // Validate file exists
    if (!fs.existsSync(filePath)) {
        console.error(chalk.red(`Error: File not found: ${filePath}`));
        throw new Error(`File not found: ${filePath}`);
    }

    if (truncate && !dryRun) {
        console.log(chalk.red(`Truncating table ${tableName} as requested`));
        await db(tableName).truncate();
    }

    console.log(chalk.blue(`Importing data from ${filePath} to table ${tableName}`));
    if (dryRun) {
        console.log(chalk.yellow('DRY RUN: No data will be inserted into the database'));
    }

    // Get the actual number of lines in the file
    const totalLines = parseInt(execSync(`wc -l < "${filePath}"`).toString().trim(), 10);

    // Initialize progress bar
    const progress = new cliProgress.SingleBar({
        format: 'Importing [{bar}] {percentage}% | ETA: {eta}s | {value}/{total} lines',
        barCompleteChar: '=',
        barIncompleteChar: ' ',
    });
    progress.start(totalLines, 0);

    let records: DbStatCanOdaRecordGeogAsText[] = [];
    let totalProcessed = 0;
    let totalInserted = 0;
    let startTime = Date.now();

    try {
        await readStreamStep<StatCanOdaCsvRecord>(filePath, async (i, csvRecord) => {
            try {
                const dbRecord = csvToDbAsText(csvRecord);
                records.push(dbRecord);

                // Insert in batches
                if (records.length >= batchSize) {
                    if (!dryRun) {
                        await insertBatch(records, tableName);
                        totalInserted += records.length;
                    }
                    records = [];
                }

                totalProcessed++;

                // Update progress bar
                const elapsedSeconds = (Date.now() - startTime) / 1000;
                const speed = Math.round(totalProcessed / elapsedSeconds);
                progress.update(totalProcessed, { speed });
            } catch (error) {
                progress.stop();
                console.error(`Error processing record at line ${i + 2}:`, error);
                throw error;
            }
        });

        // Insert any remaining records
        if (records.length > 0 && !dryRun) {
            await insertBatch(records, tableName);
            totalInserted += records.length;
        }

        progress.stop();

        console.log(chalk.green('\nImport completed successfully!'));
        console.log(`Total records processed: ${chalk.cyan(totalProcessed)}`);
        console.log(`Total records inserted: ${chalk.cyan(totalInserted)}`);

        // Calculate and display performance metrics
        const elapsedSeconds = (Date.now() - startTime) / 1000;
        const recordsPerSecond = Math.round(totalProcessed / elapsedSeconds);
        console.log(`Time elapsed: ${chalk.cyan(formatTime(elapsedSeconds))}`);
        console.log(`Performance: ${chalk.cyan(recordsPerSecond)} records/second`);
    } catch (error) {
        progress.stop();
        console.error(chalk.red('Error during import:'), error);
        throw error;
    } finally {
        // Close database connection
        await db.destroy();
    }
}

async function insertBatch(records: DbStatCanOdaRecordGeogAsText[], tableName: string) {
    try {
        await db(tableName).insert(records).onConflict('id').merge();
    } catch (error) {
        console.error('Error inserting batch:', error);
        throw error;
    }
}

function formatTime(seconds: number): string {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const remainingSeconds = Math.floor(seconds % 60);

    return [
        hours.toString().padStart(2, '0'),
        minutes.toString().padStart(2, '0'),
        remainingSeconds.toString().padStart(2, '0'),
    ].join(':');
}
