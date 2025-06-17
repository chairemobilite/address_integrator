import { db } from '../../db/statCanOda/connection.js';
import { exec } from 'child_process';
import fs from 'fs';
import { StatsResult } from '../statTypes.js';

export const generateMultiSourceDistanceHistogram = async (): Promise<StatsResult> => {
    try {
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

        // Create query that gets counts for all distance fields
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
            google_counts AS (
                SELECT 
                    CASE
                        WHEN distance_gmaps_validated_meters IS NULL THEN 'No match'
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN distance_gmaps_validated_meters > ${min} THEN '>${min}m'`
                                    : `WHEN distance_gmaps_validated_meters BETWEEN ${min} AND ${max} THEN '${min}-${max}m'`
                            )
                            .join('\n')}
                    END as range,
                    count(*) as count
                FROM ${process.env.DB_DECLARED_SCHEMA}.pois
                WHERE is_only_for_validated_distance IS NOT TRUE 
                AND is_validatable IS NOT NULL 
                AND validated_geog IS NOT NULL
                GROUP BY range
            ),
            PROPERTY_REGISTRY_counts AS (
                SELECT 
                    CASE
                        WHEN distance_PROPERTY_REGISTRY_validated_meters IS NULL THEN 'No match'
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN distance_PROPERTY_REGISTRY_validated_meters > ${min} THEN '>${min}m'`
                                    : `WHEN distance_PROPERTY_REGISTRY_validated_meters BETWEEN ${min} AND ${max} THEN '${min}-${max}m'`
                            )
                            .join('\n')}
                    END as range,
                    count(*) as count
                FROM ${process.env.DB_DECLARED_SCHEMA}.pois
                WHERE is_only_for_validated_distance IS NOT TRUE 
                AND is_validatable IS NOT NULL 
                AND validated_geog IS NOT NULL
                GROUP BY range
            ),
            osm_counts AS (
                SELECT 
                    CASE
                        WHEN distance_osm_validated_meters IS NULL THEN 'No match'
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN distance_osm_validated_meters > ${min} THEN '>${min}m'`
                                    : `WHEN distance_osm_validated_meters BETWEEN ${min} AND ${max} THEN '${min}-${max}m'`
                            )
                            .join('\n')}
                    END as range,
                    count(*) as count
                FROM ${process.env.DB_DECLARED_SCHEMA}.pois
                WHERE is_only_for_validated_distance IS NOT TRUE 
                AND is_validatable IS NOT NULL 
                AND validated_geog IS NOT NULL
                GROUP BY range
            ),
            overture_counts AS (
                SELECT 
                    CASE
                        WHEN distance_overture_validated_meters IS NULL THEN 'No match'
                        ${ranges
                            .map(([min, max]) =>
                                max === Infinity
                                    ? `WHEN distance_overture_validated_meters > ${min} THEN '>${min}m'`
                                    : `WHEN distance_overture_validated_meters BETWEEN ${min} AND ${max} THEN '${min}-${max}m'`
                            )
                            .join('\n')}
                    END as range,
                    count(*) as count
                FROM ${process.env.DB_DECLARED_SCHEMA}.pois
                WHERE is_only_for_validated_distance IS NOT TRUE 
                AND is_validatable IS NOT NULL 
                AND validated_geog IS NOT NULL
                GROUP BY range
            )
            SELECT 
                r.range,
                r.range_min,
                COALESCE(g.count, 0) as google_count,
                COALESCE(o.count, 0) as osm_count,
                COALESCE(ov.count, 0) as overture_count,
                COALESCE(lr.count, 0) as PROPERTY_REGISTRY_count
            FROM ranges r
            LEFT JOIN google_counts g ON r.range = g.range
            LEFT JOIN osm_counts o ON r.range = o.range
            LEFT JOIN overture_counts ov ON r.range = ov.range
            LEFT JOIN PROPERTY_REGISTRY_counts lr ON r.range = lr.range
            ORDER BY r.range_min;
        `;

        const results = await db.raw(query);
        const rows = results.rows;

        // Modified R script for grouped bars
        const rScript = `
            library(ggplot2)
            library(reshape2)  # for melting data frame

            # Create data frame
            df <- data.frame(
                range = c(${rows.map((r: any) => `"${r.range}"`).join(',')}),
                google = c(${rows.map((r: any) => r.google_count).join(',')}),
                PROPERTY_REGISTRY = c(${rows.map((r: any) => r.PROPERTY_REGISTRY_count).join(',')}),
                osm = c(${rows.map((r: any) => r.osm_count).join(',')}),
                overture = c(${rows.map((r: any) => r.overture_count).join(',')})
            )

            range_levels <- c(
                "0-10m", "11-25m", "26-50m", "51-100m", "101-250m",
                "251-500m", "501-1000m", "1001-2500m", "2501-5000m",
                ">5001m", "No match"
            )
            df$range <- factor(df$range, levels = range_levels)

            # Melt the data frame for ggplot
            df_melted <- melt(df, id.vars = "range", variable.name = "source", value.name = "count")

            # Calculate percentages
            df_melted$percentage <- ave(df_melted$count, df_melted$source, 
                                      FUN = function(x) x/sum(x) * 100)

            max_value <- max(df_melted$count)
            grid_step <- 25
            max_grid <- ceiling(max_value / grid_step) * grid_step

            # Create plot
            p <- ggplot(df_melted, aes(x = range, y = count, fill = source)) +
                geom_bar(stat = "identity", position = position_dodge(width = 0.9)) +
                geom_hline(yintercept = seq(0, max_grid, grid_step), col = "white", linewidth = 0.3) +
                geom_text(aes(label = sprintf("%d (%.1f%%)", count, percentage)),
                         angle = 90,
                         position = position_dodge(width = 0.9),
                         vjust = 0.5, hjust = -0.1, size = 2.5) +
                scale_fill_manual(labels = c("Google Places", "Property Assessment Roll", "OpenStreetMap", "Overture Places"),
                                  values = c("google" = "#99082a", 
                                           "PROPERTY_REGISTRY" = "#b66cb8",
                                           "osm" = "#e88502", 
                                           "overture" = "#5d9137")) +
                scale_y_continuous(breaks = seq(0, max_grid, grid_step)) +
                theme_minimal() +
                theme(
                    axis.text.x = element_text(angle = 90, hjust = 1),
                    legend.position = "top",
                    legend.title = element_blank(),
                    panel.grid.major = element_blank(),
                    panel.grid.minor = element_blank(),
                ) +
                 
                labs(
                    title = "Distance Distribution by Data Source",
                    x = "Distance Range",
                    y = "Count"
                )

            # Save plot
            ggsave("src/rScripts/tmp/temp_plot_multisource.svg", p, 
                   width = 12, height = 8, dpi = 300)
        `;

        fs.writeFileSync('src/rScripts/tmp/temp_multisource_script.R', rScript);

        return new Promise((resolve, reject) => {
            exec('Rscript src/rScripts/tmp/temp_multisource_script.R', (error) => {
                if (error) {
                    /* eslint-disable no-console */
                    console.error('Error executing R script:', error);
                    /* eslint-enable no-console */
                    reject(error);
                    return;
                }

                const svg = fs.readFileSync('src/rScripts/tmp/temp_plot_multisource.svg', 'utf8');

                // Clean up temporary files
                fs.unlinkSync('src/rScripts/tmp/temp_multisource_script.R');
                fs.unlinkSync('src/rScripts/tmp/temp_plot_multisource.svg');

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
