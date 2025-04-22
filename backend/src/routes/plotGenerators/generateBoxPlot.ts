import { StatField, StatsResult } from '../statTypes.js';
import { db } from '../../db/statCanOda/connection.js';
import { exec } from 'child_process';
import fs from 'fs';

export const generateBoxPlot = async (
    field: StatField,
    groupBy: string,

    results?: any,
    orderBy: string = 'none'
): Promise<StatsResult> => {
    try {
        // Get the data from database
        /* eslint-disable no-console */
        console.log(`Fetching data for ${field.fieldName} grouped by ${groupBy}`);
        /* eslint-enable no-console */

        if (results === undefined) {
            results = await db('pois')
                .withSchema(process.env.DB_DECLARED_SCHEMA as string)
                .select(groupBy, field.fieldName)
                .whereNotNull(field.fieldName)
                .whereNotNull(groupBy)
                .whereRaw(
                    'is_validatable IS NOT NULL AND is_only_for_validated_distance IS NOT TRUE'
                )
                .orderBy(groupBy);
        }

        /* eslint-disable no-console */
        console.log(`Found ${results.length} results`);
        console.log('Sample of results:', results.slice(0, 5));
        /* eslint-enable no-console */

        const rScript = `
            library(ggplot2)
            source("src/rScripts/boxplot.R")
            data <- c(${results.map((r: any) => r[field.fieldName]).join(',')})
            groups <- c(${results.map((r: any) => `"${r[groupBy]}"`).join(',')})
            generate_boxplot(
                data, 
                groups,
                data,
                "src/rScripts/tmp/temp_plot_${field.fieldName}_by_${groupBy}.svg",
                "${field.title}",
                "${field.xLabel}",
                "${field.yLabel}",
                FALSE,
                "${orderBy}"
            )
        `;

        fs.writeFileSync(
            `src/rScripts/tmp/temp_${field.fieldName}_by_${groupBy}_script.R`,
            rScript
        );

        return new Promise((resolve, reject) => {
            exec(
                `Rscript src/rScripts/tmp/temp_${field.fieldName}_by_${groupBy}_script.R`,
                (error, stdout, stderr) => {
                    /* eslint-disable no-console */
                    // Log R output
                    if (stdout) console.log('R output:', stdout);
                    if (stderr) console.error('R stderr:', stderr);
                    if (error) {
                        console.error('Error executing R script:', error);
                        reject(error);
                        return;
                    }

                    const svg = fs.readFileSync(
                        `src/rScripts/tmp/temp_plot_${field.fieldName}_by_${groupBy}.svg`,
                        'utf8'
                    );

                    // Clean up temporary files
                    fs.unlinkSync(
                        `src/rScripts/tmp/temp_${field.fieldName}_by_${groupBy}_script.R`
                    );
                    fs.unlinkSync(
                        `src/rScripts/tmp/temp_plot_${field.fieldName}_by_${groupBy}.svg`
                    );

                    resolve({
                        data: results.rows,
                        svg: svg,
                    });
                    /* eslint-enable no-console */
                }
            );
        });
    } catch (error) {
        /* eslint-disable no-console */
        console.error('Database error:', error);
        /* eslint-enable no-console */
        throw error;
    }
};
