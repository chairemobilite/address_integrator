#!/usr/bin/env bash
# Import the "Découpages administratifs 1/20 000" GPKG (Données Québec, MRNF) into the
# DB_QUEBEC_MUNICIPALITIES_SCHEMA tables (see syncFromBoundaries.sql). The polygon layers (arron_s, comet_s,
# mrc_s, munic_s and regio_s) are loaded in a temporary staging schema, converted to 2D EPSG:4326,
# then synced into the administrative tables. The staging schema is dropped at the end.
#
# Usage: backend/src/db/quebecMunicipalities/importBoundaries.sh [SDA.gpkg | SDA.gpkg.zip]
# Without argument, the latest version is downloaded from Données Québec.
set -euo pipefail

SDA_URL="https://diffusion.mern.gouv.qc.ca/diffusion/RGQ/Vectoriel/Theme/Local/SDA_20k/GPKG/SDA.gpkg.zip"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL=("${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1)
SCHEMA="${DB_QUEBEC_MUNICIPALITIES_SCHEMA:?DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set}"
STAGING="${SCHEMA}_gpkg_import"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"; "${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE"' EXIT

INPUT="${1:-}"
if [ -z "$INPUT" ]; then
    echo "⏳ Downloading $SDA_URL..."
    INPUT="$TMP_DIR/SDA.gpkg.zip"
    curl -sSfL -o "$INPUT" "$SDA_URL"
fi
if [[ "$INPUT" == *.zip ]]; then
    unzip -q -o "$INPUT" -d "$TMP_DIR"
    INPUT="$(find "$TMP_DIR" -name '*.gpkg' | head -n 1)"
fi
[ -f "$INPUT" ] || { echo "❌ GPKG file not found: $INPUT"; exit 1; }

echo "⏳ Loading polygon layers of $INPUT into staging schema \"$STAGING\"..."
"${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE; CREATE SCHEMA \"$STAGING\""
ogr2ogr -f PostgreSQL PG:"host=$DB_HOST port=$DB_PORT user=$DB_USER dbname=$DB_NAME" "$INPUT" \
    -lco SCHEMA="$STAGING" -lco GEOMETRY_NAME=geom -lco FID=gid \
    -nlt PROMOTE_TO_MULTI -dim XY -t_srs EPSG:4326 \
    arron_s comet_s mrc_s munic_s regio_s

echo "⏳ Syncing \"$SCHEMA\" tables with the GPKG layers..."
"${PSQL[@]}" -1 \
    -v schema="$SCHEMA" \
    -v staging="$STAGING" \
    -v combined_schema="${DB_COMBINED_SCHEMA:?DB_COMBINED_SCHEMA is not set}" \
    -v combined_streets="${DB_COMBINED_TABLE_STREETS:?DB_COMBINED_TABLE_STREETS is not set}" \
    -v mrcs="${DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS:?DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS is not set}" \
    -v municipalities="${DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES:?DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set}" \
    -v boroughs="${DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS:?DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS is not set}" \
    -v regions="${DB_QUEBEC_MUNICIPALITIES_TABLE_REGIONS:?DB_QUEBEC_MUNICIPALITIES_TABLE_REGIONS is not set}" \
    -v metropolitan_communities="${DB_QUEBEC_MUNICIPALITIES_TABLE_COMMUNAUTES_METROPOLITAINES:?DB_QUEBEC_MUNICIPALITIES_TABLE_COMMUNAUTES_METROPOLITAINES is not set}" \
    -f "$SCRIPT_DIR/syncFromBoundaries.sql"

echo "✅ Done."
