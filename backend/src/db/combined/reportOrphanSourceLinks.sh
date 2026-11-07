#!/usr/bin/env bash
# Report links from combined tables to source identifiers missing from the current source tables
# (see reportOrphanSourceLinks.sql). Run after each source import.
#
# Usage: backend/src/db/combined/reportOrphanSourceLinks.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"

ADDRESSES="${DB_COMBINED_TABLE_ADDRESSES:?DB_COMBINED_TABLE_ADDRESSES is not set}"
# The property registry read by the code: the one of another server when DB_PROPERTY_REGISTRY_REMOTE is true (see
# propertyRegistry/remote.sh)
REMOTE_SUFFIX=""
[ "${DB_PROPERTY_REGISTRY_REMOTE:-}" != true ] || REMOTE_SUFFIX=_remote
"${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1 \
    -v combined="${DB_COMBINED_SCHEMA:?DB_COMBINED_SCHEMA is not set}" \
    -v streets="${DB_COMBINED_TABLE_STREETS:?DB_COMBINED_TABLE_STREETS is not set}" \
    -v addresses="$ADDRESSES" \
    -v addresses_pr_id_provincs="${ADDRESSES}_pr_id_provincs" \
    -v addresses_osm_ids="${ADDRESSES}_osm_ids" \
    -v dgeq="${DB_DGEQ_SCHEMA:?DB_DGEQ_SCHEMA is not set}" \
    -v dgeq_odonyms="${DB_DGEQ_TABLE_ODONYMS:?DB_DGEQ_TABLE_ODONYMS is not set}" \
    -v dgeq_addresses="${DB_DGEQ_TABLE_ADDRESSES:?DB_DGEQ_TABLE_ADDRESSES is not set}" \
    -v rqa="${DB_RQA_SCHEMA:?DB_RQA_SCHEMA is not set}" \
    -v rqa_addresses="${DB_RQA_TABLE_ADDRESSES:?DB_RQA_TABLE_ADDRESSES is not set}" \
    -v oda="${DB_STAT_CAN_ODA_SCHEMA:?DB_STAT_CAN_ODA_SCHEMA is not set}" \
    -v oda_table="${DB_STAT_CAN_ODA_TABLE:?DB_STAT_CAN_ODA_TABLE is not set}" \
    -v pr="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}${REMOTE_SUFFIX}" \
    -v pr_table="${DB_PROPERTY_REGISTRY_TABLE:?DB_PROPERTY_REGISTRY_TABLE is not set}" \
    -v osm="${DB_OPENSTREETMAP_SCHEMA:?DB_OPENSTREETMAP_SCHEMA is not set}" \
    -v osm_addresses="${DB_OPENSTREETMAP_TABLE_ADDRESSES:?DB_OPENSTREETMAP_TABLE_ADDRESSES is not set}" \
    -f "$SCRIPT_DIR/reportOrphanSourceLinks.sql"
