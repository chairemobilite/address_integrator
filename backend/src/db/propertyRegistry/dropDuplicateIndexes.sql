-- The property registry dump can index the same columns twice under different names (ex: a GiST index on
-- property_registry.geog from the migration and another one from the table it was copied from): each
-- index of the schema identical to a constraint index, or to another index of an earlier name, is
-- dropped.
--
-- Usage: psql -v schema=... -f dropDuplicateIndexes.sql

SELECT format('DROP INDEX %I.%I', n.nspname, dropped.relname)
FROM pg_index d
JOIN pg_class dropped ON dropped.oid = d.indexrelid
JOIN pg_namespace n ON n.oid = dropped.relnamespace
WHERE n.nspname = :'schema'
    AND NOT EXISTS (SELECT 1 FROM pg_constraint c WHERE c.conindid = d.indexrelid)
    AND EXISTS (
        SELECT 1
        FROM pg_index k
        JOIN pg_class kept ON kept.oid = k.indexrelid
        WHERE k.indrelid = d.indrelid
            AND kept.relam = dropped.relam
            AND k.indisunique = d.indisunique
            AND k.indkey = d.indkey
            AND k.indclass = d.indclass
            AND k.indcollation = d.indcollation
            AND k.indoption = d.indoption
            AND pg_get_expr(k.indexprs, k.indrelid) IS NOT DISTINCT FROM pg_get_expr(d.indexprs, d.indrelid)
            AND pg_get_expr(k.indpred, k.indrelid) IS NOT DISTINCT FROM pg_get_expr(d.indpred, d.indrelid)
            AND (
                EXISTS (SELECT 1 FROM pg_constraint c WHERE c.conindid = k.indexrelid)
                OR kept.relname < dropped.relname
            )
    )
ORDER BY 1
\gexec
