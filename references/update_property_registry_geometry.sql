-- Step 1: Create temporary table to hold CSV data
CREATE TABLE property_registry_2025.temp_pr_updates (
    id_provinc character varying (23),
    geog GEOGRAPHY(Point, 4326),
    geog_changed_entrance_aligned BOOLEAN,
    geog_changed_entrance_aligned_distance_m BIGINT,
    geog_approximate BOOLEAN,
    geog_approximate_max_error_distance_m INTEGER,
    is_ignored BOOLEAN,
    code_int INTEGER
);

-- Step 2: Load CSV data into temporary table
-- Replace 'your_csv_file_path.csv' with the actual path to your CSV file
-- Adjust the column order if needed based on your CSV structure
COPY property_registry_2025.temp_pr_updates(id_provinc, geog, geog_changed_entrance_aligned, geog_changed_entrance_aligned_distance_m, geog_approximate, geog_approximate_max_error_distance_m, is_ignored, code_int) 
FROM 'CSVFILE' WITH (FORMAT csv, HEADER true);

-- Step 3: Update the main table using the temporary data
UPDATE property_registry_2025.property_registry AS pr
SET 
    geog = temp.geog,
    geog_changed_entrance_aligned = temp.geog_changed_entrance_aligned,
    geog_changed_entrance_aligned_distance_m = temp.geog_changed_entrance_aligned_distance_m,
    geog_approximate = temp.geog_approximate,
    geog_approximate_max_error_distance_m = temp.geog_approximate_max_error_distance_m,
    is_ignored = temp.is_ignored
FROM property_registry_2025.temp_pr_updates AS temp
WHERE pr.id_provinc = temp.id_provinc;

-- Step 5: Clean up temporary table (optional, will be dropped automatically at end of session)
DROP TABLE property_registry_2025.temp_pr_updates;
