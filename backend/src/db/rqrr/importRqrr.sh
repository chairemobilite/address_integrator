#!/usr/bin/env bash
# Replace the DB_RQRR_TABLE_ROAD_SEGMENTS table with the "Référentiel québécois du réseau routier" GPKG
# (Données Québec, MRNF). The RQRR layer is loaded in a temporary staging schema with a 2D EPSG:4326
# geometry, then copied in a single transaction. The staging schema is dropped at the end.
#
# Usage: backend/src/db/rqrr/importRqrr.sh [RQRR.gpkg | RQRR_GPKG.zip]
# Without argument, the latest version is downloaded from Données Québec.
set -euo pipefail

RQRR_URL="https://diffusion.mern.gouv.qc.ca/diffusion/RGQ/Vectoriel/Theme/Local/RQRR/GPKG/RQRR_GPKG.zip"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$ROOT_DIR/.env"
set +a
export PGPASSWORD="${DB_PASSWORD:-}"
PSQL=("${PSQL_PATH:-psql}" -h "$DB_HOST" -p "$DB_PORT" -U "$DB_USER" -d "$DB_NAME" -X -q -v ON_ERROR_STOP=1)
SCHEMA="${DB_RQRR_SCHEMA:?DB_RQRR_SCHEMA is not set}"
TABLE="${DB_RQRR_TABLE_ROAD_SEGMENTS:?DB_RQRR_TABLE_ROAD_SEGMENTS is not set}"
STAGING="${SCHEMA}_gpkg_import"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"; "${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE"' EXIT

INPUT="${1:-}"
if [ -z "$INPUT" ]; then
    echo "⏳ Downloading $RQRR_URL..."
    INPUT="$TMP_DIR/RQRR_GPKG.zip"
    curl -sSfL -o "$INPUT" "$RQRR_URL"
fi
if [[ "$INPUT" == *.zip ]]; then
    unzip -q -o "$INPUT" -d "$TMP_DIR"
    INPUT="$(find "$TMP_DIR" -name '*.gpkg' | head -n 1)"
fi
[ -f "$INPUT" ] || { echo "❌ GPKG file not found: $INPUT"; exit 1; }

echo "⏳ Loading the RQRR layer of $INPUT into staging schema \"$STAGING\"..."
"${PSQL[@]}" -c "DROP SCHEMA IF EXISTS \"$STAGING\" CASCADE; CREATE SCHEMA \"$STAGING\""
ogr2ogr -f PostgreSQL PG:"host=$DB_HOST port=$DB_PORT user=$DB_USER dbname=$DB_NAME" "$INPUT" \
    -lco SCHEMA="$STAGING" -lco GEOMETRY_NAME=geom -lco FID=gid \
    -nlt LINESTRING -dim XY -t_srs EPSG:4326 -nln rqrr \
    RQRR

COLUMNS="identifiant_unique_reseau_routier, date_diffusion_version, date_creation, date_modification, date_fin,
    seqodo_gauche, odonyme_recompose_normal_gauche, discriminant_odonyme_gauche, odonyme_officiel_ctop_gauche,
    renvoi_seqodo_gauche, code_municipalite_gauche, code_arrondissement_gauche,
    seqodo_droite, odonyme_recompose_normal_droite, discriminant_odonyme_droite, odonyme_officiel_ctop_droite,
    renvoi_seqodo_droite, code_municipalite_droite, code_arrondissement_droite,
    numero_route, classification_routiere, caracteristique_route, numero_route_chevauchant,
    sens_circulation, interdiction_virage_gauche, interdiction_virage_droite, vitesse, vitesse_multiple, vitesse_horaire,
    indicateur_structure, numero_dossier_structure, nom_structure, nom_obstacle_structure, type_structure,
    longueur_structure_mm, niveau_etagement_structure"

echo "⏳ Replacing \"$SCHEMA\".\"$TABLE\"..."
"${PSQL[@]}" -1 <<SQL
TRUNCATE "$SCHEMA"."$TABLE" RESTART IDENTITY;
INSERT INTO "$SCHEMA"."$TABLE" ($COLUMNS, municipality_code_gauche, municipality_code_droite, geog)
SELECT $COLUMNS,
    CASE WHEN code_municipalite_gauche ~ '^[0-9]+$' THEN code_municipalite_gauche::integer END,
    CASE WHEN code_municipalite_droite ~ '^[0-9]+$' THEN code_municipalite_droite::integer END,
    geom::geography
FROM "$STAGING".rqrr;
SQL

echo "✅ Done: $("${PSQL[@]}" -Atc "SELECT count(*) FROM \"$SCHEMA\".\"$TABLE\"") road segments."
