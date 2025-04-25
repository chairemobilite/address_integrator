# CLI Tools

## Quebec Odonyms Import Tool

A command-line tool to import Quebec official and desofficialized odonyms data from CSV files into the database.

### Prerequisites

- Node.js and Yarn installed
- Database connection configured in `.env.json`
- CSV files with Quebec official and desofficialized odonyms data

### Installation

The tool is part of the project and will be compiled when you run:

```bash
yarn compile
```

### Usage

After compilation, you can run the tool using:

```bash
yarn import:quebec-odonyms -o <path-to-official-csv> -f <path-to-desofficialized-csv>
```

Or directly:

```bash
node backend/dist/cli/importQuebecOdonymsCli.js -o <path-to-official-csv> -f <path-to-desofficialized-csv>
```

### Options

- `-o, --official-file <path>`: Path to the official odonyms CSV file (required)
- `-f, --desofficialized-file <path>`: Path to the desofficialized odonyms CSV file (required)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the tables before inserting data

### Examples

Import data from CSV files:

```bash
yarn import:quebec-odonyms -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv
```

Import with a custom batch size:

```bash
yarn import:quebec-odonyms -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv -b 500
```

Dry run (validate without inserting):

```bash
yarn import:quebec-odonyms -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv --dry-run
```

Truncate tables before importing:

```bash
yarn import:quebec-odonyms -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv -d
```

### CSV Format

#### Official Odonyms CSV Format

The official odonyms CSV file should have the following columns:

- `Identifiant`: Unique identifier (number)
- `Toponyme`: Name of the odonym (string)
- `Numero_MTQ`: MTQ number (optional string)
- `Type_entite`: Entity type (string)
- `Code_geographique`: Geographic code (number)
- `Municipalite`: Municipality name (string)
- `Designation`: Designation (optional string)
- `Code_geographique_avant_fusion`: Geographic code before merger (optional number)
- `Municipalite_avant_fusion`: Municipality name before merger (optional string)
- `Designation_avant_fusion`: Designation before merger (optional string)
- `Date_decision`: Decision date (string in date format)
- `Date_parution`: Publication date (string in date format)
- `Origine_linguistique`: Linguistic origin (optional string)
- `Partie_specifique`: Specific part (optional string)
- `Partie_generique`: Generic part (optional string)
- `Sexe`: Gender (optional string, if the street name is a person name)

#### Desofficialized Odonyms CSV Format

The desofficialized odonyms CSV file should have the following columns:

- `Identifiant`: Original identifier (number)
- `Ancien_nom_officiel`: Former official name (string)
- `Identifiant_du_nom_officiel`: Official name identifier (optional number)
- `Nom_officiel`: Official name (optional string)
- `Type_entite`: Entity type (string)
- `Code_geographique`: Geographic code (number)
- `Municipalite`: Municipality name (string)
- `Designation`: Designation (optional string)
- `Code_geographique_avant_fusion`: Geographic code before merger (optional number)
- `Municipalite_avant_fusion`: Municipality name before merger (optional string)
- `Designation_avant_fusion`: Designation before merger (optional string)
- `Date_decision`: Decision date (string in date format)
- `Origine_linguistique`: Linguistic origin (optional string)
- `Partie_specifique`: Specific part (optional string)
- `Partie_generique`: Generic part (optional string)
- `Sexe`: Gender (optional string, if the street name is a person name)

The importer will process both files and insert the records into their respective database tables, with proper progress tracking and error handling.
