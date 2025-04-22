import { execSync } from 'child_process';
import fs from 'fs';
import chalk from 'chalk';
import cliProgress from 'cli-progress';
import '../dotenv.config.js';
import { db } from '../db/quebecOdonyms/connection.js';
import { readStreamStep } from '../utils/lineByLinePapaparse.js';
import { csvOfficialToDb, csvDesofficializedToDb } from '../mappers/quebecOdonymsMapper.js';
import {
    OfficialOdonymCsvRecord,
    DesofficializedOdonymCsvRecord,
    DbOfficialOdonymRecord,
    DbDesofficializedOdonymRecord,
} from 'shared/src/types/quebecOdonyms.js';

/* eslint-disable no-console */

export type ImportQuebecOdonymsOptions = {
    officialFile: string;
    desofficializedFile: string;
    batchSize: string;
    officialTable: string;
    desofficializedTable: string;
    dryRun: boolean;
    truncate: boolean;
};

export async function main(options: ImportQuebecOdonymsOptions): Promise<void> {
    const batchSize = parseInt(options.batchSize, 10);
    const dryRun = options.dryRun;
    const truncate = options.truncate;

    // Validate files exist
    if (!fs.existsSync(options.officialFile)) {
        throw new Error(`Official odonyms file not found: ${options.officialFile}`);
    }
    if (!fs.existsSync(options.desofficializedFile)) {
        throw new Error(`Desofficialized odonyms file not found: ${options.desofficializedFile}`);
    }

    if (truncate && !dryRun) {
        console.log(chalk.red(`Truncating table ${options.desofficializedTable} as requested`));
        await db.raw(
            `TRUNCATE TABLE ${options.desofficializedTable}, ${options.officialTable} CASCADE`
        );
    }

    console.log(chalk.blue('Starting Quebec odonyms import...'));

    // Import official odonyms
    console.log(chalk.blue(`\nImporting official odonyms from ${options.officialFile}`));
    await importOfficialOdonyms(options.officialFile, options.officialTable, batchSize, dryRun);

    // Import desofficialized odonyms
    console.log(
        chalk.blue(`\nImporting desofficialized odonyms from ${options.desofficializedFile}`)
    );
    await importDesofficializedOdonyms(
        options.desofficializedFile,
        options.desofficializedTable,
        batchSize,
        dryRun
    );

    console.log(chalk.green('\nImport completed successfully!'));
}

async function importOfficialOdonyms(
    filePath: string,
    tableName: string,
    batchSize: number,
    dryRun: boolean
): Promise<void> {
    const totalLines = parseInt(execSync(`wc -l < "${filePath}"`).toString().trim(), 10);

    const progress = new cliProgress.SingleBar({
        format: 'Official odonyms [{bar}] {percentage}% | ETA: {eta}s | {value}/{total} records',
        barCompleteChar: '=',
        barIncompleteChar: ' ',
    });
    progress.start(totalLines - 1, 0); // -1 for header row

    let records: DbOfficialOdonymRecord[] = [];
    let totalProcessed = 0;
    let totalInserted = 0;
    let startTime = Date.now();

    try {
        await readStreamStep<OfficialOdonymCsvRecord>(filePath, async (i, csvRecord) => {
            try {
                const dbRecord = csvOfficialToDb(csvRecord);
                records.push(dbRecord);

                if (records.length >= batchSize) {
                    if (!dryRun) {
                        await db(tableName).insert(records).onConflict('id').merge();
                        totalInserted += records.length;
                    }
                    records = [];
                }

                totalProcessed++;
                progress.update(totalProcessed);
            } catch (error) {
                progress.stop();
                console.error(`Error processing official record at line ${i + 2}:`, error);
                throw error;
            }
        });

        if (records.length > 0 && !dryRun) {
            await db(tableName).insert(records).onConflict('id').merge();
            totalInserted += records.length;
        }

        progress.stop();
        logImportStats('Official odonyms', totalProcessed, totalInserted, startTime);
    } catch (error) {
        progress.stop();
        throw error;
    }
}

async function importDesofficializedOdonyms(
    filePath: string,
    tableName: string,
    batchSize: number,
    dryRun: boolean
): Promise<void> {
    const totalLines = parseInt(execSync(`wc -l < "${filePath}"`).toString().trim(), 10);

    const progress = new cliProgress.SingleBar({
        format: 'Desofficialized odonyms [{bar}] {percentage}% | ETA: {eta}s | {value}/{total} records',
        barCompleteChar: '=',
        barIncompleteChar: ' ',
    });
    progress.start(totalLines - 1, 0); // -1 for header row

    let records: DbDesofficializedOdonymRecord[] = [];
    let totalProcessed = 0;
    let totalInserted = 0;
    let startTime = Date.now();

    try {
        await readStreamStep<DesofficializedOdonymCsvRecord>(filePath, async (i, csvRecord) => {
            try {
                const dbRecord = csvDesofficializedToDb(csvRecord);
                records.push(dbRecord);

                if (records.length >= batchSize) {
                    if (!dryRun) {
                        await db(tableName).insert(records).onConflict('id').merge();
                        totalInserted += records.length;
                    }
                    records = [];
                }

                totalProcessed++;
                progress.update(totalProcessed);
            } catch (error) {
                progress.stop();
                console.error(`Error processing desofficialized record at line ${i + 2}:`, error);
                throw error;
            }
        });

        if (records.length > 0 && !dryRun) {
            await db(tableName).insert(records).onConflict('id').merge();
            totalInserted += records.length;
        }

        progress.stop();
        logImportStats('Desofficialized odonyms', totalProcessed, totalInserted, startTime);
    } catch (error) {
        progress.stop();
        throw error;
    }
}

function logImportStats(
    type: string,
    totalProcessed: number,
    totalInserted: number,
    startTime: number
): void {
    const elapsedSeconds = (Date.now() - startTime) / 1000;
    const recordsPerSecond = Math.round(totalProcessed / elapsedSeconds);

    console.log(`\n${type} import statistics:`);
    console.log(`Total records processed: ${chalk.cyan(totalProcessed)}`);
    console.log(`Total records inserted: ${chalk.cyan(totalInserted)}`);
    console.log(`Time elapsed: ${chalk.cyan(formatTime(elapsedSeconds))}`);
    console.log(`Performance: ${chalk.cyan(recordsPerSecond)} records/second`);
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
