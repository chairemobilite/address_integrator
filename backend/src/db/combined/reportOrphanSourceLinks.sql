-- Report links from combined tables to source identifiers that no longer exist in the current source
-- tables (combined tables have no foreign keys to sources, which are replaced at each import).
-- Orphans are usually addresses or odonyms removed from a source, or identifiers changed by the source.
--
-- Usage: psql -v combined=... -v streets=... -v addresses=... -v addresses_pr_id_provincs=... -v addresses_osm_ids=... -v dgeq=... -v dgeq_odonyms=... -v dgeq_addresses=...
--     -v rqa=... -v rqa_addresses=... -v oda=... -v oda_table=... -v pr=... -v pr_table=... -v osm=... -v osm_addresses=...
--     -f reportOrphanSourceLinks.sql

WITH links (link, id, found) AS (
    SELECT 'combined_streets.dgeq_odonym_no_sequence', s.dgeq_odonym_no_sequence::text,
        EXISTS (SELECT 1 FROM :"dgeq".:"dgeq_odonyms" o WHERE o.no_sequence = s.dgeq_odonym_no_sequence)
    FROM :"combined".:"streets" s WHERE s.dgeq_odonym_no_sequence IS NOT NULL
    UNION ALL
    SELECT 'combined_addresses.dgeq_no_sequence', a.dgeq_no_sequence::text,
        EXISTS (SELECT 1 FROM :"dgeq".:"dgeq_addresses" d WHERE d.no_sequence = a.dgeq_no_sequence)
    FROM :"combined".:"addresses" a WHERE a.dgeq_no_sequence IS NOT NULL
    UNION ALL
    SELECT 'combined_addresses.rqa_id', a.rqa_id,
        EXISTS (SELECT 1 FROM :"rqa".:"rqa_addresses" r WHERE r.identifiant_unique_adresse = a.rqa_id)
    FROM :"combined".:"addresses" a WHERE a.rqa_id IS NOT NULL
    UNION ALL
    SELECT 'combined_addresses.stat_can_oda_original_id', a.stat_can_oda_original_id,
        EXISTS (SELECT 1 FROM :"oda".:"oda_table" o WHERE o.original_id = a.stat_can_oda_original_id)
    FROM :"combined".:"addresses" a WHERE a.stat_can_oda_original_id IS NOT NULL
    UNION ALL
    SELECT 'combined_addresses_pr_id_provincs.pr_id_provinc', l.pr_id_provinc,
        EXISTS (SELECT 1 FROM :"pr".:"pr_table" p WHERE p.id_provinc = l.pr_id_provinc)
    FROM :"combined".:"addresses_pr_id_provincs" l
    UNION ALL
    SELECT 'combined_addresses_osm_ids.osm_id', l.osm_id,
        EXISTS (SELECT 1 FROM :"osm".:"osm_addresses" o WHERE o.osm_id = l.osm_id)
    FROM :"combined".:"addresses_osm_ids" l
)
SELECT link,
    count(*) AS linked,
    count(*) FILTER (WHERE NOT found) AS orphaned,
    (array_agg(id ORDER BY id) FILTER (WHERE NOT found))[1:5] AS orphan_examples
FROM links
GROUP BY link
ORDER BY link;
