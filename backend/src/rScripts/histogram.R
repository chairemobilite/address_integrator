generate_histogram <- function(counts, labels, grid_step, filepath, title, x_label, y_label, sort_by_count = TRUE) {
    # Create data frame and order by counts
    if (sort_by_count) {
        df <- data.frame(
            category = factor(labels, levels = labels[order(counts, decreasing = TRUE)]),
            count = counts
        )
    } else {
        df <- data.frame(
            category = factor(labels),
            count = counts
        )
    }
    df$category <- factor(df$category, levels = df$category)
    label_count <- length(labels)
    
    # Calculate max y for grid lines
    max_y <- max(counts)
    max_grid <- ceiling(max_y / grid_step) * grid_step

    # Create plot
    p <- ggplot(df, aes(x = category, y = count)) +

        # Add bars
        geom_col(fill = "#999999", alpha = 1.0, width = 0.5, 
                 position = position_dodge(width = 0.1)) +
        # Add white grid lines on top of bars
        geom_hline(yintercept = seq(0, max_grid, grid_step), col = "white", linewidth = 0.3) +
        # Add percentage labels
        geom_text(aes(label = sprintf("%d\n(%.1f%%)", count, count/sum(count)*100)),
                 vjust = -0.5, size = 3) +
        # Set y-axis breaks to match grid steps
        scale_y_continuous(breaks = seq(0, max_grid, grid_step)) +
        coord_cartesian(clip = "off") +
        # Customize theme
        theme_minimal() +
        theme(
            axis.title.x = element_text(hjust=1),
            axis.title.y = element_text(hjust=1),
            axis.text.x = element_text(angle = 90, hjust=1, vjust=0.5),  # Added vjust=0.5
            panel.grid.major = element_blank(),
            panel.grid.minor = element_blank(),
            plot.title = element_text(hjust = 0.5),
            plot.subtitle = element_text(hjust = 0.5)
        ) +
        # Labels
        labs(
            title = title,
            x = x_label,
            y = y_label
        )
    # Save plot
    ggsave(filepath, p, width = max(ceiling(label_count/2), 2.5), height = 6)
}