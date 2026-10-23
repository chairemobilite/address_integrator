# Quebec Municipalities Geography Shapes Import Guide

This guide explains how to import Quebec administrative boundaries (municipalities, MRCs, and boroughs) geography shapes into PostgreSQL/PostGIS using ogr2ogr from the official Données Québec source.

## Data Source

**Official Source**: [Données Québec - Découpages administratifs](https://www.donneesquebec.ca/recherche/dataset/decoupages-administratifs)

**Provider**: Ministère des Ressources naturelles et des Forêts (MRNF)
**License**: Attribution (CC-BY 4.0)
**Update Frequency**: Monthly (when modifications occur)
**Coverage**: All of Quebec

The dataset includes administrative boundaries for:

- Boroughs (Arrondissements)
- Municipalities, unorganized territories, and Indigenous territories (Municipalités, territoires non organisés et territoires autochtones)
- Administrative regions, metropolitan communities, and MRCs (Régions administratives, communautés métropolitaines, et MRC)

## Automatic Import

Downloads the latest 1/20 000 GPKG, imports the polygon layers (`arron_s`, `comet_s`, `mrc_s`, `munic_s`, `regio_s`) in 2D EPSG:4326 into a temporary staging schema (dropped at the end), then syncs the MRCs, municipalities, arrondissements, regions and metropolitan communities tables with these layers ([`syncFromBoundaries.sql`](../../../../backend/src/db/quebecMunicipalities/syncFromBoundaries.sql)): names, MRC links and merged boundaries are updated, new territories are added and territories absent from the GPKG (such as merged municipalities) are deleted, cascading to their combined streets. The Répertoire des municipalités CSV import is then optional (contacts, officials, population, etc.). Finally, municipalities dissolved by MRC are compared with MRC boundaries: differences point to municipal boundaries to fix. Requires `ogr2ogr` in `PATH` (included with Postgres.app on macOS):

```bash
yarn import:quebecMunicipalities:boundaries [path/to/SDA.gpkg(.zip)]
```

The manual steps below describe the same process.

## Prerequisites

### Software Requirements

1. **GDAL/OGR** - Geographic Data Abstraction Library

    ```bash
    # On macOS with Homebrew
    brew install gdal

    # On Ubuntu/Debian
    sudo apt-get install gdal-bin

    # On CentOS/RHEL
    sudo yum install gdal
    ```

2. **PostgreSQL with PostGIS extension**

    ```sql
    CREATE EXTENSION IF NOT EXISTS postgis;
    ```

3. **Database schema** (should match your existing municipalities schema)
    ```sql
    CREATE SCHEMA IF NOT EXISTS quebec_municipalities_2025;
    ```

### File Download

1. Visit [Données Québec - Découpages administratifs](https://www.donneesquebec.ca/recherche/dataset/decoupages-administratifs)
2. Download **"Découpages administratifs 1/20 000 (format FGDB)"** (File Geodatabase format)
3. Extract the downloaded file to get the `.gdb` directory (e.g., `SDA.data.gdb`)

## Import needed layers

```bash
ogr2ogr -f "PostgreSQL" \
    -lco SCHEMA=quebec_municipalities_2025 \
    -lco GEOMETRY_NAME=geom \
    -lco FID=gid \
    -a_srs EPSG:4326 \
    PG:"host=localhost port=PORT user=postgres password=PASSWORD dbname=address_integrator" \
    PATH_TO_SDA.data.gdb \
    MRC_S ARRON_S MUNIC_S
```

### 3. Link with Existing Data

```sql
-- Example: Link geometry with your existing municipalities table
ALTER TABLE quebec_municipalities_2025.municipalities
ADD COLUMN geom geometry(MultiPolygon, 4326);

UPDATE quebec_municipalities_2025.municipalities m
SET geog = g.geom
FROM quebec_municipalities_2025.munic_s g
WHERE m.code = g.mus_co_geo::text;
```

## Validation Queries

### Check Import Success

```sql
-- Count imported features for the three main layers
SELECT
    'Municipalities' as layer, COUNT(*) as count
FROM quebec_municipalities_2025.munic_s
UNION ALL
SELECT
    'MRCs' as layer, COUNT(*) as count
FROM quebec_municipalities_2025.mrc_s
UNION ALL
SELECT
    'Boroughs' as layer, COUNT(*) as count
FROM quebec_municipalities_2025.arrond_s;
```

### Verify Spatial Data

```sql
-- Check coordinate system for municipalities
SELECT ST_SRID(geom) as srid, COUNT(*)
FROM quebec_municipalities_2025.munic_s
GROUP BY ST_SRID(geom);

-- Check geometry validity
SELECT COUNT(*) as invalid_geometries
FROM quebec_municipalities_2025.munic_s
WHERE NOT ST_IsValid(geom);

-- Get bounding box
SELECT
    ST_XMin(ST_Extent(geom)) as min_x,
    ST_YMin(ST_Extent(geom)) as min_y,
    ST_XMax(ST_Extent(geom)) as max_x,
    ST_YMax(ST_Extent(geom)) as max_y
FROM quebec_municipalities_2025.munic_s;
```

## Troubleshooting

### Common Issues and Solutions

1. **Permission Denied**

    ```bash
    # Ensure database user has necessary permissions
    GRANT USAGE ON SCHEMA quebec_municipalities_2025 TO your_user;
    GRANT CREATE ON SCHEMA quebec_municipalities_2025 TO your_user;
    ```

2. **PostGIS Extension Missing**

    ```sql
    CREATE EXTENSION IF NOT EXISTS postgis;
    ```

3. **Schema Doesn't Exist**

    ```sql
    CREATE SCHEMA IF NOT EXISTS quebec_municipalities_2025;
    ```

4. **Coordinate System Issues**

    ```bash
    # Check source SRS
    ogrinfo -al -so PATH_TO_SDA.data.gdb MUNIC_S

    # Force coordinate system if needed
    ogr2ogr ... -a_srs EPSG:4326 -t_srs EPSG:4326 ...
    ```

5. **Large File Import Issues**
    ```bash
    # Use transactions and chunking for large files
    ogr2ogr -f "PostgreSQL" \
        -lco SCHEMA=quebec_municipalities_2025 \
        -gt 65536 \
        ...
    ```

## Integration with Address Normalization Project

This geographic data complements the administrative data imported via the Quebec municipalities CSV import tool. Together, they provide:

1. **Administrative attributes** (from CSV import): Names, codes, contact information, officials
2. **Geographic boundaries** (from this geography import): Spatial extents, coordinates, areas

### Linking the Data

```sql
-- Example: Create a view combining both datasets
CREATE VIEW quebec_municipalities_2025.municipalities_complete AS
SELECT
    m.*,
    g.geom,
    ST_Area(g.geom::geography) / 1000000 as area_km2_calculated,
    ST_Centroid(g.geom) as centroid
FROM quebec_municipalities_2025.municipalities m
LEFT JOIN quebec_municipalities_2025.munic_s g ON m.code = g.mus_co_geo::text;
```

## Data Citation

When using this data, please cite:

> MINISTÈRE DES RESSOURCES NATURELLES ET DES FORÊTS. Découpages administratifs, [Jeu de données], dans Données Québec, 2018, mis à jour le 28 mai 2025. [https://www.donneesquebec.ca/recherche/dataset/decoupages-administratifs], (consulté le [date]).

## License

This data is provided under the **Attribution (CC-BY 4.0)** license by the Government of Quebec. You are free to use, modify, and distribute the data with proper attribution.

## Support

For questions about:

- **The geographic data**: Contact geoboutique@mrnf.gouv.qc.ca
- **ogr2ogr usage**: Refer to [GDAL documentation](https://gdal.org/programs/ogr2ogr.html)
- **PostGIS**: Refer to [PostGIS documentation](https://postgis.net/docs/)
