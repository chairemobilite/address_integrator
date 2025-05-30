# Fetch Streets CLI Tool

A command-line tool to fetch street data from multiple sources (OpenStreetMap, Quebec Odonyms, Adresses Quebec) with interactive municipality selection.

## Features

### Interactive Municipality Selection

When no municipality is specified via command-line arguments, the tool provides an interactive autocomplete search with multiple search modes:

**Search Options:**

- 🏙️ **Search by municipality name**: Search using municipality names (e.g., "Montréal", "Québec")
- 🔢 **Search by municipality code**: Search using municipality codes (e.g., "66023", "23027")
- 🔍 **Search both**: Search across both names and codes simultaneously

**Features:**

- Type at least 2 characters to trigger autocomplete search
- Shows up to 10 matching results from the DGEQ municipalities database
- Smart ordering: exact matches first, then partial matches
- Displays municipality names with codes (when available)
- Navigation options: search again, change search type, or cancel

### Command Line Arguments

- `--municipality <NAME>` or `-m <NAME>`: Filter by municipality name
- `--municipality-code <CODE>` or `-c <CODE>`: Filter by municipality code
- `--search <STREET_NAME>` or `-s <STREET_NAME>`: Search for streets by name
- `--limit <NUMBER>` or `-l <NUMBER>`: Limit the number of results (default: 100)
- `--output <FORMAT>` or `-o <FORMAT>`: Output format: json, summary, detailed (default: summary)
- `--source <SOURCE>`: Fetch from specific source: osm, quebec-official, quebec-desofficialized, adresses-quebec, all (default: all)

## Usage Examples

### Interactive Mode

```bash
# Start interactive municipality selection
cargo run --bin fetch-streets

# Interactive with search term
cargo run --bin fetch-streets -- --search "rue Saint"
```

### Non-Interactive Mode

```bash
# Fetch streets for a specific municipality
cargo run --bin fetch-streets -- --municipality "Montréal" --limit 50

# Search streets in a municipality by code
cargo run --bin fetch-streets -- --municipality-code 66023 --search "avenue"

# Get detailed output in JSON format
cargo run --bin fetch-streets -- --municipality "Québec" --output json
```

## Interactive Flow

1. **Start the tool** without municipality arguments
2. **Choose search type**: Select between name search, code search, or both
3. **Enter search term**: Type 2+ characters to trigger autocomplete search
4. **Review results**: Browse up to 10 matching municipalities
5. **Select municipality**: Choose from results or navigate back/search again
6. **Proceed with street data fetching** using selected municipality

### Example Interactive Session

```
🏘️  Municipality Selection
Search for municipalities by name or code.
Press Ctrl+C to cancel.

? How would you like to search? ›
❯ 🏙️  Search by municipality name
  🔢 Search by municipality code
  🔍 Search both (name and code)
  ❌ Cancel

? Search by name (min 2 characters) › mont
🔍 Searching...

? Found 5 municipalities: ›
❯ Montréal (66023)
  Montmagny (18050)
  Montpellier (81065)
  Mont-Royal (66058)
  Mont-Saint-Hilaire (58227)
  🔄 Search again
  ⬅️  Back to search type
  ❌ Cancel

✅ Selected: Montréal (66023)
```

## Output Formats

- **summary** (default): Shows counts and sample data from each source
- **detailed**: Shows full details for all records
- **json**: Raw JSON output for programmatic use

## Data Sources

The tool aggregates data from:

- 🗺️ **OpenStreetMap Streets**: Street geometries and metadata
- 🏷️ **OSM Localized Tags**: Multi-language street names
- 🏛️ **Quebec Official Odonyms**: Official street name registry
- 📜 **Quebec Desofficialized Odonyms**: Historical street names
- 🛣️ **Adresses Quebec Routes**: Provincial road database

## Requirements

- DGEQ municipalities database must be populated
- Database connections configured for all data sources
- Rust environment with required dependencies
