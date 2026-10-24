#!/usr/bin/env bash
# Replace the DB_QUEBEC_ODONYMS_SCHEMA tables with the latest official and desofficialized odonyms CSV files
# (Données Québec, Commission de toponymie). Desofficialized odonyms link former names to their current official
# name, which allows detecting street name changes. Uses the import-quebec-odonyms CLI with --truncate.
#
# Usage: backend/src/db/quebecOdonyms/importOdonyms.sh [official.csv desofficialized.csv]
# Without arguments, the latest versions are downloaded from Données Québec.
set -euo pipefail

OFFICIAL_URL="https://www.donneesquebec.ca/recherche/dataset/332c8139-4d32-4825-9131-6dea1c7e6b68/resource/b624278b-d22d-443e-bc0d-dd976ac995c7/download/odonymes_officiels.csv"
DESOFFICIALIZED_URL="https://www.donneesquebec.ca/recherche/dataset/d1829191-4639-498a-b9f8-9aed20b81f48/resource/c761903f-5370-4da6-b0c5-4348730dbeca/download/odonymes_desofficialises.csv"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

OFFICIAL="${1:-}"
DESOFFICIALIZED="${2:-}"
if [ -z "$OFFICIAL" ]; then
    echo "⏳ Downloading official and desofficialized odonyms..."
    OFFICIAL="$TMP_DIR/odonymes_officiels.csv"
    DESOFFICIALIZED="$TMP_DIR/odonymes_desofficialises.csv"
    curl -sSfL -o "$OFFICIAL" "$OFFICIAL_URL"
    curl -sSfL -o "$DESOFFICIALIZED" "$DESOFFICIALIZED_URL"
fi
[ -f "$OFFICIAL" ] && [ -f "$DESOFFICIALIZED" ] || { echo "❌ Usage: $0 [official.csv desofficialized.csv]"; exit 1; }
OFFICIAL="$(realpath "$OFFICIAL")"
DESOFFICIALIZED="$(realpath "$DESOFFICIALIZED")"

cd "$ROOT_DIR/rust"
cargo run --release --bin import-quebec-odonyms -- -o "$OFFICIAL" -f "$DESOFFICIALIZED" --truncate

echo "✅ Done."
