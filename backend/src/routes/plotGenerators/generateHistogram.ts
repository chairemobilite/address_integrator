import { StatField, StatsResult } from '../statTypes.js';
import { db } from '../../db/statCanOda/connection.js';
import { exec } from 'child_process';
import fs from 'fs';

export const generateHistogram = async (field: StatField, results?: any): Promise<StatsResult> => {
    try {
        if (results === undefined) {
            results = await db('pois')
                .withSchema(process.env.DB_DECLARED_SCHEMA as string)
                .whereRaw(
                    `
                is_validatable IS NOT NULL AND
                /*is_touched_by_telephonic_interviewer IS NOT TRUE AND*/
                is_only_for_validated_distance IS NOT TRUE AND
                last_action != 'shortcut' AND
                place_type != 'home'${field.whereClause ? ` AND (${field.whereClause})` : ''}
            `
                )
                .select(field.fieldName)
                .groupBy(field.fieldName)
                .select(db.raw('count(*) as count'))
                .orderBy('count', 'desc');
        }

        const rScript = `
            library(ggplot2)
            source("src/rScripts/histogram.R")
            source("src/rScripts/getGridStep.R")
            counts <- c(${results.map((r: any) => r.count).join(',')})
            labels <- c(${results.map((r: any) => `"${r[field.fieldName]}"`).join(',')})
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
                    data: results,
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
