#!/usr/bin/env bash
# Report the mean, median, minimum and maximum durations of the actions timed by hand in the validation UI, by
# type of action (see reportActionTimings.sql).
#
# Usage: backend/src/db/combined/reportActionTimings.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"

"${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -P pager=off -v ON_ERROR_STOP=1 \
    -v combined="${DB_COMBINED_SCHEMA:?DB_COMBINED_SCHEMA is not set}" \
    -v action_timings="${DB_COMBINED_TABLE_ACTION_TIMINGS:-combined_action_timings}" \
    -f "$SCRIPT_DIR/reportActionTimings.sql"
