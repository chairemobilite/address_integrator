#!/usr/bin/env bash
# Create (link) or drop (unlink) the property registry of another server (postgres_fdw) next to the local one
# (DB_PROPERTY_REGISTRY_SCHEMA), in the schema <schema>_remote: the code reads it when DB_PROPERTY_REGISTRY_REMOTE is
# true, the other schemas staying local (see linkRemote.sql). The remote server is set in .env:
# DB_PROPERTY_REGISTRY_REMOTE_HOST, _PORT, _NAME, _USER, _PASSWORD and _SCHEMA (the remote schema).
#
# Usage: backend/src/db/propertyRegistry/remote.sh link|unlink
set -euo pipefail

ACTION="${1:?Usage: $0 link|unlink}"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
SCHEMA="${DB_PROPERTY_REGISTRY_SCHEMA:?DB_PROPERTY_REGISTRY_SCHEMA is not set}"
# Same suffix as `REMOTE_SUFFIX` in rust/backend/src/db/property_registry/connection.rs
SUFFIX=_remote
VARIABLES=(-v schema="$SCHEMA" -v remote_schema_local="${SCHEMA}${SUFFIX}" -v suffix="$SUFFIX"
    -v server=property_registry_remote)

case "$ACTION" in
    link)
        VARIABLES+=(
            -v remote_host="${DB_PROPERTY_REGISTRY_REMOTE_HOST:?DB_PROPERTY_REGISTRY_REMOTE_HOST is not set}"
            -v remote_port="${DB_PROPERTY_REGISTRY_REMOTE_PORT:-5432}"
            -v remote_name="${DB_PROPERTY_REGISTRY_REMOTE_NAME:?DB_PROPERTY_REGISTRY_REMOTE_NAME is not set}"
            -v remote_user="${DB_PROPERTY_REGISTRY_REMOTE_USER:?DB_PROPERTY_REGISTRY_REMOTE_USER is not set}"
            -v remote_password="${DB_PROPERTY_REGISTRY_REMOTE_PASSWORD:-}"
            -v remote_schema="${DB_PROPERTY_REGISTRY_REMOTE_SCHEMA:-$SCHEMA}"
        )
        SQL_FILE="$DIR/linkRemote.sql"
        ;;
    unlink) SQL_FILE="$DIR/unlinkRemote.sql" ;;
    *) echo "Usage: $0 link|unlink"; exit 1 ;;
esac

"${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1 --single-transaction \
    "${VARIABLES[@]}" -f "$SQL_FILE"
if [ "$ACTION" = link ]; then
    echo "✅ Remote property registry linked: read with DB_PROPERTY_REGISTRY_REMOTE=true in .env (restart the api-server)"
else
    echo "✅ Remote property registry dropped: set DB_PROPERTY_REGISTRY_REMOTE=false in .env (restart the api-server)"
fi
