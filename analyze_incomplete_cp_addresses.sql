-- Analyze incomplete Canada Post addresses in combined_addresses table
-- Check for addresses missing municipality, QC, and postal code

-- Query 1: Find addresses with incomplete Canada Post full addresses
SELECT 
    canada_post_full_address,
    COUNT(*) as count,
    CASE 
        WHEN canada_post_full_address IS NULL THEN 'NULL'
        WHEN canada_post_full_address NOT LIKE '%,%' THEN 'No commas (incomplete)'
        WHEN canada_post_full_address NOT LIKE '%QC%' THEN 'Missing QC'
        WHEN canada_post_full_address ~ '^[0-9]+[A-Z]* [A-Za-z].*[^,]$' THEN 'Ends without comma'
        ELSE 'Other pattern'
    END as issue_type
FROM combined_2025.combined_addresses 
WHERE is_in_cp = true
    AND (
        canada_post_full_address IS NULL 
        OR canada_post_full_address NOT LIKE '%QC%'
        OR canada_post_full_address NOT LIKE '%,%'
    )
GROUP BY canada_post_full_address, issue_type
ORDER BY count DESC
LIMIT 20;

-- Query 2: Sample of incomplete addresses with postal data available
SELECT 
    canada_post_full_address,
    postal_municipality_name,
    postal_code,
    civic_number,
    unit_number,
    civic_number_suffix
FROM combined_2025.combined_addresses 
WHERE is_in_cp = true
    AND canada_post_full_address IS NOT NULL 
    AND canada_post_full_address NOT LIKE '%,%'
    AND postal_municipality_name IS NOT NULL 
LIMIT 10;

-- Query 3: Count of complete vs incomplete CP addresses
SELECT 
    CASE 
        WHEN canada_post_full_address IS NULL THEN 'NULL'
        WHEN canada_post_full_address LIKE '%QC%' AND canada_post_full_address LIKE '%,%' THEN 'Complete'
        ELSE 'Incomplete'
    END as completeness,
    COUNT(*) as count
FROM combined_2025.combined_addresses 
WHERE is_in_cp = true
GROUP BY completeness;
