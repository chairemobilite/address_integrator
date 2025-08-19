UPDATE combined_2025.combined_addresses 
SET canada_post_full_address = 
    canada_post_full_address || ', ' || postal_municipality_name || ', QC' || ', ' || postal_code
WHERE canada_post_full_address IS NOT NULL 
    AND canada_post_full_address NOT LIKE '%,%'  -- No commas = incomplete (just street address)
    AND canada_post_full_address NOT LIKE '%QC%'
	AND postal_municipality_name IS NOT NULL 
    AND LENGTH(TRIM(canada_post_full_address)) > 0;