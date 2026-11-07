#!/usr/bin/env bash
# Replace the property registry schema (DB_PROPERTY_REGISTRY_SCHEMA) with a new plain-SQL pg_dump.
# The dump is loaded as-is in its own schema (ex: "2026"), columns are compared with the current
# schema (warning only, the dump is the source of truth), then schemas are swapped by renaming. The previous schema is kept as <schema>_old_<timestamp>.
#
# Usage: backend/src/db/propertyRegistry/replaceFromDump.sh /path/to/property_registry_quebec_YYYY_*.sql
set -euo pipefail

DUMP_FILE="${1:?Usage: $0 <dump.sql>}"
ROOT_DIR="$(cd "$(dirname "$0")/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL=("${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -v ON_ERROR_STOP=1 -q)
TARGET="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}"

# The dump creates its own schema, ex: CREATE SCHEMA "2026";
SOURCE=$(head -n 200 "$DUMP_FILE" | sed -n 's/^CREATE SCHEMA "\{0,1\}\([^";]*\)"\{0,1\};$/\1/p' | head -n 1)
[ -n "$SOURCE" ] || { echo "❌ No CREATE SCHEMA found in dump header"; exit 1; }
[ "$SOURCE" != "$TARGET" ] || { echo "❌ Dump schema is the same as target schema ($TARGET)"; exit 1; }
if [ -n "$("${PSQL[@]}" -tAc "SELECT 1 FROM pg_namespace WHERE nspname = '$SOURCE'")" ]; then
    echo "❌ Schema \"$SOURCE\" already exists, drop it first"; exit 1
fi

echo "⏳ Loading $DUMP_FILE into schema \"$SOURCE\"..."
"${PSQL[@]}" -f "$DUMP_FILE"

# Columns (name + type) present in one schema but not the other, for tables existing in the target
DIFF=$("${PSQL[@]}" -tAc "
    WITH cols AS (
        SELECT table_schema, table_name, column_name, data_type, udt_name
        FROM information_schema.columns WHERE table_schema IN ('$SOURCE', '$TARGET')
    ),
    src AS (SELECT table_name, column_name, data_type, udt_name FROM cols WHERE table_schema = '$SOURCE'),
    tgt AS (SELECT table_name, column_name, data_type, udt_name FROM cols WHERE table_schema = '$TARGET')
    SELECT format('missing in new: %s.%s (%s)', table_name, column_name, udt_name)
    FROM (SELECT * FROM tgt EXCEPT SELECT * FROM src) t
    UNION ALL
    SELECT format('added in new: %s.%s (%s)', table_name, column_name, udt_name)
    FROM (SELECT * FROM src EXCEPT SELECT * FROM tgt) s")
# The dump is the source of truth: differences are reported, not blocking.
if [ -n "$DIFF" ]; then
    echo "⚠️  Column differences with previous schema (check Rust/TS code compatibility):"
    echo "$DIFF"
fi

BACKUP="${TARGET}_old_$(date +%Y%m%dT%H%M%S)"
if [ -n "$("${PSQL[@]}" -tAc "SELECT 1 FROM pg_namespace WHERE nspname = '$TARGET'")" ]; then
    echo "⏳ Swapping schemas: \"$TARGET\" → \"$BACKUP\", \"$SOURCE\" → \"$TARGET\""
    # Views of other schemas (ex: combined pr_addresses) follow the renamed tables to the backup
    # schema: they are recreated on the new schema, in the same transaction as the swap.
    "${PSQL[@]}" -c "BEGIN; ALTER SCHEMA \"$TARGET\" RENAME TO \"$BACKUP\"; ALTER SCHEMA \"$SOURCE\" RENAME TO \"$TARGET\";
        DO \$\$
        DECLARE view_oid oid;
        BEGIN
            FOR view_oid IN
                SELECT DISTINCT r.ev_class
                FROM pg_depend d
                JOIN pg_rewrite r ON r.oid = d.objid
                JOIN pg_class v ON v.oid = r.ev_class
                JOIN pg_class t ON t.oid = d.refobjid
                WHERE d.classid = 'pg_rewrite'::regclass
                AND v.relkind = 'v'
                AND t.relnamespace = '\"$BACKUP\"'::regnamespace
                AND v.relnamespace <> t.relnamespace
            LOOP
                RAISE NOTICE 'Recreating view % on \"$TARGET\"', view_oid::regclass;
                EXECUTE format('CREATE OR REPLACE VIEW %s AS %s', view_oid::regclass,
                    replace(pg_get_viewdef(view_oid), quote_ident('$BACKUP') || '.', quote_ident('$TARGET') || '.'));
            END LOOP;
        END
        \$\$;
        COMMIT;"
else
    BACKUP=""
    "${PSQL[@]}" -c "ALTER SCHEMA \"$SOURCE\" RENAME TO \"$TARGET\";"
fi
"${PSQL[@]}" -v schema="$TARGET" -f "$(dirname "$0")/dropDuplicateIndexes.sql"
# The dump has no code_int for the units of the unorganized territories (NRxxx)
bash "$(dirname "$0")/assignUnorganizedTerritories.sh"
"${PSQL[@]}" -c "ANALYZE \"$TARGET\".property_registry; ANALYZE \"$TARGET\".property_registry_addresses;"

echo "✅ Done. Row counts:"
"${PSQL[@]}" -tAc "SELECT 'property_registry: ' || count(*) FROM \"$TARGET\".property_registry
    UNION ALL SELECT 'property_registry_addresses: ' || count(*) FROM \"$TARGET\".property_registry_addresses"
[ -z "$BACKUP" ] || echo "Previous schema kept. When validated: DROP SCHEMA \"$BACKUP\" CASCADE;"
