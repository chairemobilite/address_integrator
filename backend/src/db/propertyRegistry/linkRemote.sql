-- Create or recreate the property registry of another server next to the local one, read by the code when
-- DB_PROPERTY_REGISTRY_REMOTE is true: the schema :remote_schema_local gets foreign tables (postgres_fdw) on the
-- remote schema, with the local views and materialized views missing on the remote server (created by the local
-- migrations) recreated on them (a materialized view as a materialized view: like the local one, a copy of the time
-- of the link, to refresh or link again after a change of the street names of the remote server), and each view of other schemas reading the local schema (ex: combined
-- pr_addresses) gets a copy reading it, with the same suffix (see `remote_suffix` in property_registry/connection.rs).
-- The local schema is left as is. Run by remote.sh in a single transaction.
CREATE EXTENSION IF NOT EXISTS postgres_fdw;
-- The copies of the views of other schemas depend on it: dropped with it
DROP SCHEMA IF EXISTS :"remote_schema_local" CASCADE;
DROP SERVER IF EXISTS :"server" CASCADE;
-- The PostGIS operators (e.g. && on geog) are evaluated by the remote server. With the remote estimates (and the
-- statistics of the foreign tables, see the end), the joins and filters of the foreign tables are sent to the remote
-- server instead of reading whole tables; the rows are fetched by 10 000 rather than 100 (the default).
-- A connection cut without notice (e.g. this computer changing network during a query) is detected by TCP
-- keepalives: after 10 s without traffic, a probe every 5 s, the connection being closed after 3 probes without
-- answer, about 25 s in all, and the query waiting for the remote server fails. Without them, it waits for the
-- keepalives of the system, 2 hours by default. Chosen by us: short for a user waiting for the map, longer than a
-- change of Wi-Fi access point; a long query is not cut, the remote system answering the probes while it runs.
CREATE SERVER :"server" FOREIGN DATA WRAPPER postgres_fdw
    OPTIONS (host :'remote_host', port :'remote_port', dbname :'remote_name', extensions 'postgis',
        use_remote_estimate 'true', fetch_size '10000',
        keepalives_idle '10', keepalives_interval '5', keepalives_count '3');
CREATE USER MAPPING FOR CURRENT_USER SERVER :"server"
    OPTIONS (user :'remote_user', password :'remote_password');
CREATE SCHEMA :"remote_schema_local";
IMPORT FOREIGN SCHEMA :"remote_schema" FROM SERVER :"server" INTO :"remote_schema_local";

SELECT set_config('remote.local', :'schema', true), set_config('remote.remote', :'remote_schema_local', true),
    set_config('remote.suffix', :'suffix', true);
DO $$
DECLARE
    local_schema text := current_setting('remote.local');
    remote_schema text := current_setting('remote.remote');
    suffix text := current_setting('remote.suffix');
    item record;
    index_definition text;
    created boolean := true;
BEGIN
    -- A view reading another one missing yet is created at a next pass
    WHILE created LOOP
        created := false;
        FOR item IN
            SELECT c.oid, c.relname, c.relkind
            FROM pg_class c
            WHERE c.relnamespace = local_schema::regnamespace
            AND c.relkind IN ('v', 'm')
            AND NOT EXISTS (
                SELECT 1 FROM pg_class t WHERE t.relnamespace = remote_schema::regnamespace AND t.relname = c.relname
            )
        LOOP
            BEGIN
                -- A materialized view stays one, with its indexes: as a plain view, the remote tables would be read
                -- whole at each query joining it (e.g. the street names, grouped from all the addresses)
                EXECUTE format('CREATE %s VIEW %I.%I AS %s',
                    CASE item.relkind WHEN 'm' THEN 'MATERIALIZED' ELSE '' END, remote_schema, item.relname,
                    replace(pg_get_viewdef(item.oid), quote_ident(local_schema) || '.', quote_ident(remote_schema) || '.'));
                FOR index_definition IN SELECT pg_get_indexdef(i.indexrelid) FROM pg_index i WHERE i.indrelid = item.oid
                LOOP
                    EXECUTE replace(index_definition, ' ON ' || quote_ident(local_schema) || '.',
                        ' ON ' || quote_ident(remote_schema) || '.');
                END LOOP;
                RAISE NOTICE 'Created view %.% on the foreign tables', remote_schema, item.relname;
                created := true;
            EXCEPTION WHEN undefined_table OR undefined_column THEN
                RAISE NOTICE 'View %.% not created yet: %', remote_schema, item.relname, SQLERRM;
            END;
        END LOOP;
    END LOOP;
    -- The views of other schemas reading the local property registry
    FOR item IN
        SELECT DISTINCT v.oid, v.relnamespace::regnamespace::text AS schema, v.relname
        FROM pg_depend d
        JOIN pg_rewrite r ON r.oid = d.objid
        JOIN pg_class v ON v.oid = r.ev_class
        JOIN pg_class t ON t.oid = d.refobjid
        WHERE d.classid = 'pg_rewrite'::regclass
        AND v.relkind = 'v'
        AND t.relnamespace = local_schema::regnamespace
        AND v.relnamespace <> t.relnamespace
    LOOP
        EXECUTE format('CREATE VIEW %I.%I AS %s', item.schema, item.relname || suffix,
            replace(pg_get_viewdef(item.oid), quote_ident(local_schema) || '.', quote_ident(remote_schema) || '.'));
        RAISE NOTICE 'Created view %.% on the foreign tables', item.schema, item.relname || suffix;
    END LOOP;
END
$$;

-- Statistics of the foreign tables, sampled on the remote server
DO $$
DECLARE
    item record;
BEGIN
    FOR item IN
        SELECT c.relname FROM pg_class c
        WHERE c.relnamespace = current_setting('remote.remote')::regnamespace AND c.relkind = 'f'
    LOOP
        EXECUTE format('ANALYZE %I.%I', current_setting('remote.remote'), item.relname);
    END LOOP;
END
$$;
