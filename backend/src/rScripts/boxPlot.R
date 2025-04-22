generate_boxplot <- function(data, groups, values, filepath, title, x_label, y_label, rotate_labels = FALSE, order_by = c("none", "median_asc", "median_desc", "q3_asc", "q3_desc", "q1_asc", "q1_desc")) {
    # Match order_by argument (default to "none" if not valid)
    order_by <- match.arg(order_by)
    # Create a debug log file
    log_file <- "src/rScripts/tmp/debug.log"
    write("Starting plot generation...", log_file)
    
    # Convert data frame for plotting and handle NA/NULL values
    df <- data.frame(
        group = factor(ifelse(is.na(groups) | groups == "", "Unknown", as.character(groups))),
        value = values,
        stringsAsFactors = FALSE
    )
    write(sprintf("Initial data: %d rows", nrow(df)), log_file, append=TRUE)
    
    # Write first few rows for debugging
    write("First few rows:", log_file, append=TRUE)
    write(capture.output(head(df)), log_file, append=TRUE)
    
    # Remove any rows where value is NA
    df <- df[!is.na(df$value), ]
    
    # Calculate statistics for annotations
    summary_stats <- data.frame(
        group = unique(df$group),
        stringsAsFactors = FALSE
    )
    
    for(g in summary_stats$group) {
        subset <- df$value[df$group == g]
        summary_stats$min[summary_stats$group == g] <- min(subset, na.rm = TRUE)
        summary_stats$p05[summary_stats$group == g] <- quantile(subset, 0.05, na.rm = TRUE)
        summary_stats$q1[summary_stats$group == g] <- quantile(subset, 0.25, na.rm = TRUE)
        summary_stats$median[summary_stats$group == g] <- median(subset, na.rm = TRUE)
        summary_stats$q3[summary_stats$group == g] <- quantile(subset, 0.75, na.rm = TRUE)
        summary_stats$p95[summary_stats$group == g] <- quantile(subset, 0.95, na.rm = TRUE)
        summary_stats$max[summary_stats$group == g] <- max(subset, na.rm = TRUE)
        summary_stats$n[summary_stats$group == g] <- length(subset)
    }
    
    # Order groups based on specified criteria
    if (order_by != "none") {
        # Extract ordering parameter and direction
        stat_name <- sub("_(asc|desc)$", "", order_by)
        direction <- ifelse(grepl("_asc$", order_by), -1, 1)
        
        # Create ordering based on selected statistic
        ordered_groups <- summary_stats$group[order(direction * switch(stat_name,
            "median" = summary_stats$median,
            "q3" = summary_stats$q3,
            "q1" = summary_stats$q1
        ))]
        
        # Reorder factor levels
        summary_stats$group <- factor(summary_stats$group, levels = ordered_groups)
        df$group <- factor(df$group, levels = ordered_groups)
    }

    # Calculate max Q3 to set x-axis limit
    max_q3 <- max(summary_stats$q3, na.rm = TRUE)
    # Add 25% padding to ensure we see the IQR clearly
    xlim_max <- max_q3
    
    write("Summary statistics:", log_file, append=TRUE)
    write(capture.output(summary_stats), log_file, append=TRUE)
    
    # Calculate gap size (1% of the display range)
    gap_size <- xlim_max * 0.01
    
    write(sprintf("Gap size: %f", gap_size), log_file, append=TRUE)
    
    # Create the Tufte-style horizontal box plot
    p <- ggplot() +
        # Add thick line for IQR with gap at median
        geom_segment(data = summary_stats,
                    aes(x = q1, xend = median - gap_size,
                        y = group, yend = group),
                    linewidth = 0.25,  # Thicker line for IQR
                    color = "black") +
        geom_segment(data = summary_stats,
                    aes(x = median + gap_size, xend = q3,
                        y = group, yend = group),
                    linewidth = 0.25,  # Thicker line for IQR
                    color = "black") +
        geom_point(data = summary_stats,
                   aes(x = median, y = group),
                   size = 1,  # Larger median point
                   color = "black") +
       
        # Set plot limits and expand for annotations
        coord_cartesian(xlim = c(0, xlim_max)) +
        # Customize theme for Tufte-style minimalism
        theme_minimal() +
        theme(
            panel.grid.major.y = element_blank(),
            panel.grid.minor = element_blank(),
            panel.grid.major.x = element_line(color = "gray90"),
            axis.title.x = element_text(hjust = 1),
            axis.title.y = element_text(hjust = 1),
            axis.text.y = if(rotate_labels) element_text(angle = 45, hjust = 1) else element_text(),
            plot.title = element_text(hjust = 0.5),
            plot.margin = margin(20, 150, 20, 20),  # top, right, bottom, left - increased right margin
        ) +
        # Add labels
        labs(
            title = title,
            x = x_label,
            y = y_label
        )
    
    # Add annotations for statistics
    annotations <- data.frame(
        group = summary_stats$group,
        x = 0,
        label = sprintf("n=%d\nP05=%.0f Q1=%.0f Median=%.0f Q3=%.0f P95=%.0f Max=%.0f",
                      summary_stats$n,
                      #summary_stats$min,
                      summary_stats$p05,
                      summary_stats$q1,
                      summary_stats$median,
                      summary_stats$q3,
                      summary_stats$p95,
                      summary_stats$max)
    )
    
    p <- p + geom_text(data = annotations, 
                      aes(y = group, x = xlim_max, label = label),

                      vjust = 0.5,
                      hjust = 0, 
                      size = 2,
                      nudge_x = 20) +
        # Expand the plot to make room for annotations
        scale_x_continuous(
                         breaks = seq(0, ceiling(xlim_max/25)*25, by = 25),
                         expand = expansion(mult = c(0.05, 0.65))  # Increased right expansion for annotations
        )
    
    height <- max(2, 0.5 * length(unique(groups)))  # Minimum height of 2, otherwise 0.5 per group
    
    # Save plot with reduced height
    ggsave(filepath, p, width = 12, height = height, limitsize = FALSE)
    
    write("Plot saved successfully", log_file, append=TRUE)
}