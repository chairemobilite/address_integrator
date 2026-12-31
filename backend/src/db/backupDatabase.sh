#!/usr/bin/env bash
# Back up a part of the database (DB_NAME), or the first three (all), each one to a zip of one plain-SQL pg_dump file,
# readable and restorable with psql in an empty database, in this order (the views of the third one read the others):
#   - propertyRegistry: the local property registry (DB_PROPERTY_REGISTRY_SCHEMA), with the points moved in it
#   - rqa: the RQA (DB_RQA_SCHEMA), with the history of its versions
#   - others: all the other schemas. The tables of the DGEQ and of the ODA (schemas dgeq* and stat_can_oda*) and the
#     road segments of the RQRR, imported again from their files, are without data: the views of the combined schema
#     read some of them. The differences ignored or reported in the RQRR schema are dumped
#   - cadastre: the lots (schemas cadastre*), dumped alone only, as they are large and only change with a new version
# The schemas are dumped with their CREATE SCHEMA and the extensions they use, without owner nor privileges. The other
# property registries are in no part: the previous copies (<schema>_old_*), and the remote one with its postgres_fdw
# extension and server, and its view created by `yarn link:propertyRegistry` (pr_addresses_remote).
#
# Each zip is prepared in backups/, then moved to the output directory once complete: it can be a synchronized folder.
#
# Usage: backend/src/db/backupDatabase.sh <propertyRegistry|rqa|others|cadastre|all> [output directory, default:
#        DB_BACKUP_DIR, or backups when it is empty]
set -euo pipefail

USAGE="Usage: $0 <propertyRegistry|rqa|others|cadastre|all> [output directory]"
ROOT_DIR="$(cd "$(dirname "$0")/../../.." && pwd)"
case "${1:?$USAGE}" in
propertyRegistry | rqa | others | cadastre) PARTS=("$1") ;;
all) PARTS=(propertyRegistry rqa others) ;;
*) echo "❌ Unknown part: $1. $USAGE" && exit 1 ;;
esac
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
WORK_DIR="$ROOT_DIR/backups"
mkdir -p "$WORK_DIR"
OUTPUT_DIR="${2:-${DB_BACKUP_DIR:-$WORK_DIR}}"
# Not created when missing: a wrong path, or a synchronized folder not available, would go unnoticed
[ -d "$OUTPUT_DIR" ] || { echo "❌ Output directory not found: $OUTPUT_DIR"; exit 1; }
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL_BIN="${PSQL_PATH:-psql}"
# pg_dump of the same installation as psql, whose version must not be older than the server
PG_DUMP="$(dirname "$PSQL_BIN")/pg_dump"
[ -n "${PSQL_PATH:-}" ] || PG_DUMP=pg_dump
CONNECTION=(-h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME")
PSQL=("$PSQL_BIN" "${CONNECTION[@]}" -X -q -v ON_ERROR_STOP=1 -tA)

REGISTRY_SCHEMA="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}"
RQA_SCHEMA="${DB_RQA_SCHEMA:?DB_RQA_SCHEMA is not set}"
RQRR_SEGMENTS="${DB_RQRR_TABLE_ROAD_SEGMENTS:?DB_RQRR_TABLE_ROAD_SEGMENTS is not set}"

# In each part, as each one can be restored alone: the extensions, except the ones installed with PostgreSQL and the
# one of the remote property registry
EXTENSIONS="$("${PSQL[@]}" -c "SELECT extname FROM pg_extension
    WHERE extname NOT IN ('plpgsql', 'postgres_fdw') ORDER BY extname")"
EXTENSION_OPTIONS=()
while read -r extension; do
    EXTENSION_OPTIONS+=(--extension="\"$extension\"")
done <<<"$EXTENSIONS"

TIMESTAMP="$(date +%Y%m%dT%H%M%S)"
SQL_FILE=""
ZIP_FILE=""
# Neither the dump nor a partial zip is left after an error
trap 'rm -f "$SQL_FILE" "$ZIP_FILE"' EXIT

# Leave out the view of the remote property registry, and the data of the tables imported again. The migrations tables
# keep theirs: the migrations would otherwise run again on the restored tables
TABLES_WITHOUT_DATA="$("${PSQL[@]}" -c "SELECT format('%I.%I', nspname, relname)
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE relkind = 'r' AND (nspname ~ '^(dgeq|stat_can_oda)' AND relname !~ '^knex_migrations'
        OR nspname ~ '^rqrr' AND relname = '$RQRR_SEGMENTS')
    ORDER BY 1")"
TABLE_OPTIONS=(--exclude-table='*.pr_addresses_remote')
while read -r table; do
    [ -z "$table" ] || TABLE_OPTIONS+=(--exclude-table-data="$table")
done <<<"$TABLES_WITHOUT_DATA"

# Names of the schemas matching the SQL condition $1
list_schemas() {
    "${PSQL[@]}" -c "SELECT nspname FROM pg_namespace WHERE $1 ORDER BY nspname"
}

# Dump schemas in <DB_NAME>_<name>_<date>.zip
# $1: name of the part in the file name, $2...: schemas
dump_schemas() {
    # Without schema, pg_dump would dump the whole database
    [ $# -gt 1 ] || { echo "❌ No schema to dump for $1"; exit 1; }
    local name="${DB_NAME}_$1_$TIMESTAMP"
    shift
    local schema schema_options=()
    for schema in "$@"; do
        schema_options+=(--schema="\"$schema\"")
    done
    SQL_FILE="$WORK_DIR/$name.sql"
    ZIP_FILE="$WORK_DIR/$name.zip"

    echo "⏳ Dumping $* of $DB_NAME into $SQL_FILE..."
    # The public schema, selected like the others, is created by pg_dump, while every new database already has it
    "$PG_DUMP" "${CONNECTION[@]}" --format=plain --no-owner --no-privileges --encoding=UTF8 \
        "${schema_options[@]}" "${EXTENSION_OPTIONS[@]}" "${TABLE_OPTIONS[@]}" |
        sed 's/^CREATE SCHEMA public;$/CREATE SCHEMA IF NOT EXISTS public;/' >"$SQL_FILE"

    echo "⏳ Zipping into $ZIP_FILE..."
    (cd "$WORK_DIR" && zip -q "$name.zip" "$name.sql")
    rm -f "$SQL_FILE"
    # Complete: kept even if it cannot be moved
    ZIP_FILE=""
    [ "$OUTPUT_DIR" -ef "$WORK_DIR" ] || mv "$WORK_DIR/$name.zip" "$OUTPUT_DIR/"
    echo "✅ Done: $OUTPUT_DIR/$name.zip ($(du -h "$OUTPUT_DIR/$name.zip" | cut -f1))"
}

for part in "${PARTS[@]}"; do
    case "$part" in
    propertyRegistry) dump_schemas "$REGISTRY_SCHEMA" "$REGISTRY_SCHEMA" ;;
    rqa) dump_schemas "$RQA_SCHEMA" "$RQA_SCHEMA" ;;
    others)
        SCHEMAS="$(list_schemas "nspname !~ '^(pg_|property_registry|cadastre)'
            AND nspname NOT IN ('information_schema', '$RQA_SCHEMA')")"
        # shellcheck disable=SC2086
        dump_schemas others $SCHEMAS
        ;;
    cadastre)
        SCHEMAS="$(list_schemas "nspname ~ '^cadastre'")"
        # shellcheck disable=SC2086
        dump_schemas cadastre $SCHEMAS
        ;;
    esac
done
