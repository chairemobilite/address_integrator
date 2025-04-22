get_grid_step <- function(max_value, number_of_steps = 10) {
    # Base pattern of standard step intervals
    base_steps <- c(1, 2, 2.5, 5, 10)
    
    # Find the order of magnitude of the target value
    target <- max_value / number_of_steps
    magnitude <- floor(log10(target))
    
    # Try two adjacent orders of magnitude to find the best fit
    magnitude_steps <- list(
        base_steps * 10^magnitude,
        base_steps * 10^(magnitude + 1)
    )
    
    # Calculate the number of steps each grid size would produce
    all_candidates <- unlist(magnitude_steps)
    resulting_steps <- ceiling(max_value / all_candidates)
    
    # Find the step size that gives us closest to desired number of steps
    best_idx <- which.min(abs(resulting_steps - number_of_steps))
    best_step <- all_candidates[best_idx]
    
    return(best_step)
}