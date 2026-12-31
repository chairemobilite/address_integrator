#!/usr/bin/env bash
# Back up a part of the database (DB_NAME), or all of them, each one to a zip of one plain-SQL pg_dump file, readable
# and restorable with psql in an empty database, in this order (the views of the last one read the others):
#   - propertyRegistry: the local property registry (DB_PROPERTY_REGISTRY_SCHEMA), with the points moved in it
#   - rqa: the RQA (DB_RQA_SCHEMA), with the history of its versions
#   - others: all the other schemas
# The schemas are dumped with their CREATE SCHEMA and the extensions they use, without owner nor privileges. The other
# property registries are in no part: the previous copies (<schema>_old_*), and the remote one with its postgres_fdw
# extension and server, and its view created by `yarn link:propertyRegistry` (pr_addresses_remote).
#
# Usage: backend/src/db/backupDatabase.sh <propertyRegistry|rqa|others|all> [output directory, default: backups]
set -euo pipefail

USAGE="Usage: $0 <propertyRegistry|rqa|others|all> [output directory]"
ROOT_DIR="$(cd "$(dirname "$0")/../../.." && pwd)"
case "${1:?$USAGE}" in
propertyRegistry | rqa | others) PARTS=("$1") ;;
all) PARTS=(propertyRegistry rqa others) ;;
*) echo "❌ Unknown part: $1. $USAGE" && exit 1 ;;
esac
OUTPUT_DIR="${2:-$ROOT_DIR/backups}"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL_BIN="${PSQL_PATH:-psql}"
# pg_dump of the same installation as psql, whose version must not be older than the server
PG_DUMP="$(dirname "$PSQL_BIN")/pg_dump"
[ -n "${PSQL_PATH:-}" ] || PG_DUMP=pg_dump
CONNECTION=(-h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME")
PSQL=("$PSQL_BIN" "${CONNECTION[@]}" -X -q -v ON_ERROR_STOP=1 -tA)

REGISTRY_SCHEMA="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}"
RQA_SCHEMA="${DB_RQA_SCHEMA:?DB_RQA_SCHEMA is not set}"

# In each part, as each one can be restored alone: the extensions, except the ones installed with PostgreSQL and the
# one of the remote property registry
EXTENSIONS="$("${PSQL[@]}" -c "SELECT extname FROM pg_extension
    WHERE extname NOT IN ('plpgsql', 'postgres_fdw') ORDER BY extname")"
EXTENSION_OPTIONS=()
while read -r extension; do
    EXTENSION_OPTIONS+=(--extension="\"$extension\"")
done <<<"$EXTENSIONS"

mkdir -p "$OUTPUT_DIR"
TIMESTAMP="$(date +%Y%m%dT%H%M%S)"
SQL_FILE=""
ZIP_FILE=""
# Neither the dump nor a partial zip is left after an error
trap 'rm -f "$SQL_FILE" "$ZIP_FILE"' EXIT

# Dump schemas in <DB_NAME>_<name>_<date>.zip
# $1: name of the part in the file name, $2...: schemas
dump_schemas() {
    local name="${DB_NAME}_$1_$TIMESTAMP"
    shift
    local schema schema_options=()
    for schema in "$@"; do
        schema_options+=(--schema="\"$schema\"")
    done
    SQL_FILE="$OUTPUT_DIR/$name.sql"
    ZIP_FILE="$OUTPUT_DIR/$name.zip"

    echo "⏳ Dumping $* of $DB_NAME into $SQL_FILE..."
    # The public schema, selected like the others, is created by pg_dump, while every new database already has it
    "$PG_DUMP" "${CONNECTION[@]}" --format=plain --no-owner --no-privileges --encoding=UTF8 \
        "${schema_options[@]}" "${EXTENSION_OPTIONS[@]}" --exclude-table='*.pr_addresses_remote' |
        sed 's/^CREATE SCHEMA public;$/CREATE SCHEMA IF NOT EXISTS public;/' >"$SQL_FILE"

    echo "⏳ Zipping into $ZIP_FILE..."
    (cd "$OUTPUT_DIR" && zip -q "$name.zip" "$name.sql")
    echo "✅ Done: $ZIP_FILE ($(du -h "$ZIP_FILE" | cut -f1))"
    ZIP_FILE=""
    rm -f "$SQL_FILE"
}

for part in "${PARTS[@]}"; do
    case "$part" in
    propertyRegistry) dump_schemas "$REGISTRY_SCHEMA" "$REGISTRY_SCHEMA" ;;
    rqa) dump_schemas "$RQA_SCHEMA" "$RQA_SCHEMA" ;;
    others)
        OTHER_SCHEMAS="$("${PSQL[@]}" -c "SELECT nspname FROM pg_namespace
            WHERE nspname !~ '^(pg_|property_registry)' AND nspname NOT IN ('information_schema', '$RQA_SCHEMA')
            ORDER BY nspname")"
        # shellcheck disable=SC2086
        dump_schemas others $OTHER_SCHEMAS
        ;;
    esac
done
