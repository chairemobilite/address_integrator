# Quebec Administrative Boundaries Import

Imports Quebec administrative boundaries (regions, metropolitan communities, MRCs, municipalities, unorganized territories, Indigenous territories and arrondissements) into the `DB_QUEBEC_MUNICIPALITIES_SCHEMA` tables, from the official Données Québec GPKG only.

## Data Source

**Official Source**: [Données Québec - Découpages administratifs](https://www.donneesquebec.ca/recherche/dataset/decoupages-administratifs), _Découpages administratifs 1/20 000 (format GPKG)_. The 1/100 000 version is a generalization of the 1/20 000 one and is not used.

**Provider**: Ministère des Ressources naturelles et des Forêts (MRNF)
**License**: Attribution (CC-BY 4.0)
**Update Frequency**: Monthly (when modifications occur)

This compilation has no legal value: only the official documents are authoritative. Address points close to a boundary may fall on the wrong side.

## Import

Requires `psql` and `ogr2ogr` in `PATH` (both included with Postgres.app on macOS) and the quebecMunicipalities migrations (`yarn migrate:quebecMunicipalities`):

```bash
export PATH=/Applications/Postgres.app/Contents/Versions/latest/bin:$PATH
yarn import:quebecMunicipalities:boundaries [path/to/SDA.gpkg(.zip)]
```

Without argument, the latest GPKG is downloaded. The script ([`importBoundaries.sh`](importBoundaries.sh)):

1. Loads the polygon layers (`regio_s`, `comet_s`, `mrc_s`, `munic_s`, `arron_s`) in 2D EPSG:4326 into a temporary staging schema, dropped at the end.
2. Syncs the tables with these layers ([`syncFromBoundaries.sql`](syncFromBoundaries.sql)), in a single transaction:

| Table                         | GPKG layer | Key                                                      |
| ----------------------------- | ---------- | -------------------------------------------------------- |
| `regions`                     | `regio_s`  | `code` (ex: `06`)                                        |
| `communautes_metropolitaines` | `comet_s`  | `code` (ex: `663`)                                       |
| `mrcs`                        | `mrc_s`    | `geographic_code` (ex: `14`), `code` (ex: `AR140`)       |
| `municipalites`               | `munic_s`  | `code` (ex: `01023`, as in OSM), `code_int` (ex: `1023`) |
| `arrondissements`             | `arron_s`  | `code` (ex: `REA01`)                                     |

    - Names, MRC links and boundaries are updated, and new territories are added. A territory spanning several rows in a layer is merged into one multipolygon (holes are kept).
    - Territories absent from the GPKG (ex: merged municipalities) are deleted, **cascading to their combined streets**.
    - Each arrondissement is linked to the municipality containing it.

3. Checks boundaries: municipalities dissolved by MRC are compared with the MRC boundary. Differences above 100 m² point to municipal boundaries to fix.

## Data Citation

> MINISTÈRE DES RESSOURCES NATURELLES ET DES FORÊTS. Découpages administratifs, [Jeu de données], dans Données Québec, 2018, mis à jour le [date]. [https://www.donneesquebec.ca/recherche/dataset/decoupages-administratifs], (consulté le [date]).
