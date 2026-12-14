-- Durations of the actions timed by hand in the validation UI (see rust/backend/src/db/combined/action_timings.rs),
-- by type of action. A timing covering several items (e.g. streets corrected at once) counts as one duration
-- per item: its duration divided by its number of items.
--
-- Usage: psql -v combined=... -v action_timings=... -f reportActionTimings.sql

SELECT action,
    COUNT(*) AS timings,
    SUM(item_count) AS items,
    ROUND(SUM(duration_seconds) / 60.0, 1) AS total_minutes,
    ROUND(SUM(duration_seconds)::numeric / SUM(item_count), 1) AS mean_seconds_per_item,
    ROUND((PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY duration_seconds::numeric / item_count))::numeric, 1)
        AS median_seconds_per_item,
    ROUND(MIN(duration_seconds::numeric / item_count), 1) AS min_seconds_per_item,
    ROUND(MAX(duration_seconds::numeric / item_count), 1) AS max_seconds_per_item,
    MIN(created_at)::date AS first_day,
    MAX(created_at)::date AS last_day
FROM :"combined".:"action_timings"
GROUP BY action
ORDER BY action;
