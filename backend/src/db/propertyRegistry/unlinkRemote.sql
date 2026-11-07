-- Drop the property registry of another server created by linkRemote.sql, with the copies of the views of other
-- schemas reading it. The local property registry is left as is. Run by remote.sh in a single transaction.
DROP SCHEMA IF EXISTS :"remote_schema_local" CASCADE;
DROP SERVER IF EXISTS :"server" CASCADE;
