import { StatField, StatsResult } from '../statTypes.js';
import { db } from '../../db/statCanOda/connection.js';
import { exec } from 'child_process';
import fs from 'fs';

export const generateDistanceHistogram = async (field: StatField): Promise<StatsResult> => {
    try {
        // Define distance ranges (in meters)
        const ranges = [
            [0, 10],
            [11, 25],
            [26, 50],
            [51, 100],
            [101, 250],
            [251, 500],
            [501, 1000],
            [1001, 2500],
            [2501, 5000],
            [5001, Infinity],
        ];

        // Create the complete query using raw SQL to avoid Knex CTE syntax issues
        const query = `
            WITH ranges AS (
                SELECT * FROM (VALUES 
                    ${ranges
                        .map(([min, max]) =>
                            max === Infinity ? `('>${min}m', ${min})` : `('${min}-${max}m', ${min})`
                        )
                        .concat(["('No match', 999999)"])
                        .join(',\n')}
                ) AS r(range, range_min)
            ),
            counts AS (
                SELECT 
                    CASE
                        WHEN ${field.fieldName} IS NULL THEN 'No match'
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN ${field.fieldName} > ${min} THEN '>${min}m'`
                                    : `WHEN ${field.fieldName} BETWEEN ${min} AND ${max} THEN '${min}-${max}m'`
                            )
                            .join('\n')}
                    END as range,
                    CASE
                        WHEN ${field.fieldName} IS NULL THEN 999999
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN ${field.fieldName} > ${min} THEN ${min}`
                                    : `WHEN ${field.fieldName} BETWEEN ${min} AND ${max} THEN ${min}`
                            )
                            .join('\n')}
                    END as range_min,
                    count(*) as count
                FROM ${process.env.DB_DECLARED_SCHEMA}.pois
                WHERE is_only_for_validated_distance IS NOT TRUE 
                AND is_validatable IS NOT NULL 
                AND validated_geog IS NOT NULL
                GROUP BY range, range_min
            )
            SELECT 
                r.range,
                r.range_min,
                COALESCE(c.count, 0) as count
            FROM ranges r
            LEFT JOIN counts c ON r.range = c.range
            ORDER BY r.range_min;
        `;

        const results = await db.raw(query);
        const rows = results.rows; // PostgreSQL returns results in .rows

        const rScript = `
            library(ggplot2)
            source("src/rScripts/histogram.R")
            source("src/rScripts/getGridStep.R")
            counts <- c(${rows.map((r: any) => r.count).join(',')})
            labels <- c(${rows.map((r: any) => `"${r.range}"`).join(',')})
            grid_step <- get_grid_step(max(counts))
            generate_histogram(
                counts, 
                labels, 
                grid_step, 
                "src/rScripts/tmp/temp_plot_${field.fieldName}.svg", 
                "${field.title}", 
                "${field.xLabel}", 
                "${field.yLabel || 'Count'}",
                ${field.sortByCount ? 'TRUE' : 'FALSE'}
            )
        `;

        fs.writeFileSync(`src/rScripts/tmp/temp_${field.fieldName}_script.R`, rScript);

        return new Promise((resolve, reject) => {
            exec(`Rscript src/rScripts/tmp/temp_${field.fieldName}_script.R`, (error) => {
                if (error) {
                    /* eslint-disable no-console */
                    console.error('Error executing R script:', error);
                    /* eslint-enable no-console */
                    reject(error);
                    return;
                }

                const svg = fs.readFileSync(
                    `src/rScripts/tmp/temp_plot_${field.fieldName}.svg`,
                    'utf8'
                );

                // Clean up temporary files
                fs.unlinkSync(`src/rScripts/tmp/temp_${field.fieldName}_script.R`);
                fs.unlinkSync(`src/rScripts/tmp/temp_plot_${field.fieldName}.svg`);

                resolve({
                    data: rows,
                    svg: svg,
                });
            });
        });
    } catch (error) {
        /* eslint-disable no-console */
        console.error('Database error:', error);
        /* eslint-enable no-console */
        throw error;
    }
};
