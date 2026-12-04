#!/usr/bin/env bash
# Import the districts of one municipality (see the districts migration) from a polygon file readable by ogr2ogr
# (GeoJSON, shapefile, GPKG, ...). The districts of this municipality and kind are replaced by those of the file,
# in a single transaction. Features with the same name are merged into one multipolygon.
#
# Usage: backend/src/db/quebecMunicipalities/importDistricts.sh <municipality_code> <kind> <name_property> <file or URL>
# Ex: importDistricts.sh 65005 former_municipality NOM https://www.donneesquebec.ca/.../limiteanciennemunicipalite.geojson
set -euo pipefail

if [ "$#" -ne 4 ]; then
    echo "Usage: $0 <municipality_code> <kind> <name_property> <file or URL>"
    exit 1
fi
MUNICIPALITY_CODE="$1"
KIND="$2"
NAME_PROPERTY="$3"
SOURCE="$4"
[[ "$MUNICIPALITY_CODE" =~ ^[0-9]+$ ]] || { echo "❌ Municipality code must be an integer: $MUNICIPALITY_CODE"; exit 1; }

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL=("${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1)
SCHEMA="${DB_QUEBEC_MUNICIPALITIES_SCHEMA:?DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set}"
STAGING="${SCHEMA}_districts_import"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"; "${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE"' EXIT

INPUT="$SOURCE"
if [[ "$SOURCE" =~ ^https?:// ]]; then
    echo "⏳ Downloading $SOURCE..."
    INPUT="$TMP_DIR/$(basename "${SOURCE%%\?*}")"
    curl -sSfL -o "$INPUT" "$SOURCE"
fi
[ -f "$INPUT" ] || { echo "❌ File not found: $INPUT"; exit 1; }

echo "⏳ Loading $INPUT into staging schema \"$STAGING\"..."
"${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE; CREATE SCHEMA \"$STAGING\""
ogr2ogr -f PostgreSQL PG:"host=$DB_HOST port=$DB_PORT user=$DB_USER dbname=$DB_NAME" "$INPUT" \
    -lco SCHEMA="$STAGING" -lco GEOMETRY_NAME=geom -lco FID=gid -lco LAUNDER=NO \
    -nln districts -nlt PROMOTE_TO_MULTI -dim XY -t_srs EPSG:4326

echo "⏳ Replacing the $KIND districts of municipality $MUNICIPALITY_CODE..."
"${PSQL[@]}" -1 \
    -v districts="${DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS:?DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS is not set}" \
    -v schema="$SCHEMA" \
    -v staging="$STAGING" \
    -v municipality_code="$MUNICIPALITY_CODE" \
    -v kind="$KIND" \
    -v name_property="$NAME_PROPERTY" \
    -v source="$SOURCE" <<'SQL'
DELETE FROM :"schema".:"districts" WHERE municipality_code = :municipality_code AND kind = :'kind';
INSERT INTO :"schema".:"districts" (municipality_code, kind, name, source, geog)
SELECT :municipality_code, :'kind', :"name_property", :'source', ST_Multi(ST_Union(geom))::geography
FROM :"staging".districts
GROUP BY :"name_property";
SELECT name, ROUND(ST_Area(geog)::numeric / 1e6, 2) AS area_km2
FROM :"schema".:"districts"
WHERE municipality_code = :municipality_code AND kind = :'kind'
ORDER BY name;
SQL

echo "✅ Done."
