#!/usr/bin/env bash
# Back up the database (DB_NAME) to a zip of one plain-SQL pg_dump file, readable and restorable with psql in an
# empty database. All the schemas are dumped, with their CREATE SCHEMA and the extensions they use, without owner
# nor privileges, except the property registry, restored from its own source: its schemas (property_registry*),
# the postgres_fdw extension and server reading the remote one, and the view of the remote one created by
# `yarn link:propertyRegistry` (pr_addresses_remote). The view combined pr_addresses reads the local property
# registry: load it before restoring the backup (see the README).
#
# Usage: backend/src/db/backupDatabase.sh [output directory, default: backups]
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../../.." && pwd)"
OUTPUT_DIR="${1:-$ROOT_DIR/backups}"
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

# Option per schema and extension to dump: the property registry and the extensions installed with PostgreSQL
# are left out
SCHEMA_OPTIONS=()
while read -r schema; do
    SCHEMA_OPTIONS+=(--schema="\"$schema\"")
done < <("${PSQL[@]}" -c "SELECT nspname FROM pg_namespace
    WHERE nspname !~ '^(pg_|property_registry)' AND nspname <> 'information_schema' ORDER BY nspname")
EXTENSION_OPTIONS=()
while read -r extension; do
    EXTENSION_OPTIONS+=(--extension="\"$extension\"")
done < <("${PSQL[@]}" -c "SELECT extname FROM pg_extension
    WHERE extname NOT IN ('plpgsql', 'postgres_fdw') ORDER BY extname")

mkdir -p "$OUTPUT_DIR"
NAME="${DB_NAME}_$(date +%Y%m%dT%H%M%S)"
SQL_FILE="$OUTPUT_DIR/$NAME.sql"
ZIP_FILE="$OUTPUT_DIR/$NAME.zip"
# Neither the dump nor a partial zip is left after an error
trap 'rm -f "$SQL_FILE" "$ZIP_FILE"' EXIT

echo "⏳ Dumping ${#SCHEMA_OPTIONS[@]} schemas of $DB_NAME into $SQL_FILE..."
# The public schema, selected like the others, is created by pg_dump, while every new database already has it
"$PG_DUMP" "${CONNECTION[@]}" --format=plain --no-owner --no-privileges --encoding=UTF8 \
    "${SCHEMA_OPTIONS[@]}" "${EXTENSION_OPTIONS[@]}" --exclude-table='*.pr_addresses_remote' |
    sed 's/^CREATE SCHEMA public;$/CREATE SCHEMA IF NOT EXISTS public;/' >"$SQL_FILE"

echo "⏳ Zipping into $ZIP_FILE..."
(cd "$OUTPUT_DIR" && zip -q "$NAME.zip" "$NAME.sql")
trap 'rm -f "$SQL_FILE"' EXIT
echo "✅ Done: $ZIP_FILE ($(du -h "$ZIP_FILE" | cut -f1))"
