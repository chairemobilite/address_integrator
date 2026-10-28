#!/usr/bin/env bash
# Replace the DB_QUEBEC_TOPONYMS_SCHEMA desofficialized toponyms table with the latest CSV file (Données Québec,
# Commission de toponymie). Its former municipality names give the official spelling of the discriminators
# suggested when splitting a street. Uses the import-quebec-toponyms CLI.
#
# Usage: backend/src/db/quebecToponyms/importToponyms.sh [desofficialized.csv]
# Without argument, the latest version is downloaded from Données Québec.
set -euo pipefail

DESOFFICIALIZED_URL="https://www.donneesquebec.ca/recherche/api/3/action/package_show?id=toponymes-desofficialises"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

DESOFFICIALIZED="${1:-}"
if [ -z "$DESOFFICIALIZED" ]; then
    echo "⏳ Downloading desofficialized toponyms..."
    DESOFFICIALIZED="$TMP_DIR/toponymes_desofficialises.csv"
    # The CSV resource URL is read from the dataset metadata, its id changes with each new version
    CSV_URL="$(curl -sSfL "$DESOFFICIALIZED_URL" | grep -o 'https://[^"]*toponymes_desofficialises[^"]*\.csv' | head -1)"
    curl -sSfL -o "$DESOFFICIALIZED" "$CSV_URL"
fi
[ -f "$DESOFFICIALIZED" ] || { echo "❌ Usage: $0 [desofficialized.csv]"; exit 1; }
DESOFFICIALIZED="$(realpath "$DESOFFICIALIZED")"

cd "$ROOT_DIR/rust"
cargo run --release --bin import-quebec-toponyms -- -f "$DESOFFICIALIZED"

echo "✅ Done."
