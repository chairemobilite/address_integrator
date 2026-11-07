#!/usr/bin/env bash
# Give the NRxxx units of the property registry (unorganized territories grouped by MRC, without code_int), and their
# addresses, the code_int of the municipality boundary containing them (see assignUnorganizedTerritories.sql), then
# refresh the property registry street names. Run by replaceFromDump.sh after each new dump; needs the municipality
# boundaries (yarn import:quebecMunicipalities:boundaries).
#
# Usage: backend/src/db/propertyRegistry/assignUnorganizedTerritories.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL=("${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1)
SCHEMA="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}"

echo "⏳ Assigning the NRxxx units of \"$SCHEMA\" to the municipality boundaries containing them..."
"${PSQL[@]}" -1 \
    -v schema="$SCHEMA" \
    -v table="${DB_PROPERTY_REGISTRY_TABLE:?DB_PROPERTY_REGISTRY_TABLE is not set}" \
    -v addresses="${DB_PROPERTY_REGISTRY_TABLE_ADDRESSES:?DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set}" \
    -v municipalities_schema="${DB_QUEBEC_MUNICIPALITIES_SCHEMA:?DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set}" \
    -v municipalities="${DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES:?DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set}" \
    -f "$SCRIPT_DIR/assignUnorganizedTerritories.sql"
"${PSQL[@]}" -c "REFRESH MATERIALIZED VIEW \"$SCHEMA\".pr_street_names_by_municipality_code"
echo "✅ Done."
