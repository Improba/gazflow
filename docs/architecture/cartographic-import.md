# Map import v2

The v2 HTTP service accepts two layers at `POST /api/v2/networks/import` using the multipart fields `format=cartography`, `mapping` (JSON), `nodes` and `edges`. Each Shapefile layer is a ZIP archive containing its `.shp` file and companion files. The receipt contains the validated topology, initial conditions declared in the layers and values applied during import.

The importer reads one node layer and one element layer. It produces the v2 network, prescribed pressures and flows, coordinate systems used and a log of values supplied by the mapping or calculated from geometry. Technical pressure and flow bounds remain separate from prescribed conditions. The `gazflow_io::v2::cartography::import` module and `cartography-import` binary use the same reader.

From the GazFlow root, place all three files in `back/dat` and run the following in Docker.

```sh
docker compose run --rm --no-deps -T back cargo run -p gazflow-io --bin cartography-import -- dat/mapping.yaml dat/nodes.geojson dat/edges.geojson
```

The following mapping works for a point layer and a pipe layer. The log records the specified roughness for each pipe that uses it. The length calculation traverses all transformed vertices on the WGS84 ellipsoid. A length supplied as a map attribute takes precedence.

```yaml
format: geojson
atmosphere_pa_abs: 101325
nodes:
  crs: EPSG:4326
  fields:
    id: {field: code}
    kind: {field: role, values: {entree: entry, sortie: exit, interne: interior}}
    elevation: {field: altitude, unit: m}
edges:
  crs: EPSG:4326
  fields:
    id: {field: code}
    from: {field: amont}
    to: {field: aval}
    kind: {default: pipe}
    diameter: {field: diam_mm, unit: mm}
    length: {field: longueur, unit: km}
    roughness: {default: 0.05, unit: mm}
    max_pressure: {field: pmax, unit: bar_g}
```

- **Columns.** Names under `fields` identify network properties. `field` names the source column, `values` maps categories and `default` explicitly sets a fallback value. Format errors in populated columns are reported. Text IDs retain their spelling, including leading zeros. A numeric integer such as `12.0` becomes `12`. Supply fractional numeric IDs as text.
- **Units.** Lengths accept `m`, `mm` and `km`. Absolute pressures accept `Pa_abs`, `kPa_abs` and `bar_abs`. Gauge pressures `Pa_g` and `bar_g` require a positive atmospheric pressure in absolute Pa in the mapping. Pressure differences accept `Pa`, `kPa` and `bar`. Mass flows accept `kg/s` and `kg/h`.
- **CSV.** Select `format: csv`. For each layer, identify coordinate columns with `x` and `y` or a geometry column with `wkt`. For a table without geometry, supply the measured length or an explicitly declared value.
- **Shapefile.** Select `format: shapefile` and supply both `.shp` files with their companion files. The reader compares the reference system declared in the mapping against the `.prj` file when both are present and reports mismatches. File coordinates are always ordered x then y. Multipart geometry must form a continuous line in the supplied order.
- **Conditions.** `pressure` and `injection` represent simulation conditions. A condition or bound column declared with `optional: true` may be empty for nodes without that condition. `min_pressure`, `max_pressure`, `min_flow`, `max_flow` represent bounds. A topologically valid network may still require a pressure condition before simulation.

The shapefile reader follows the [ESRI specification](https://www.esri.com/content/dam/esrisites/sitecore-archive/Files/Pdfs/library/whitepapers/pdfs/shapefile.pdf) and requires no GDAL installation. It reads points and polylines, with or without Z and M, and uses the encoding declared by the `.cpg` file or `.dbf` table. A CSV `wkt` column accepts `POINT`, `LINESTRING` and `MULTILINESTRING`. Reprojection and geodesic length calculations use PROJ via pyproj, the only Python dependency, installed in the repository images, with the `.deb` package and in the Windows installer. Tests compare reader output against files written by GDAL. [PROJ geodesic calculations](https://proj.org/en/stable/geodesic.html)

For a mixed GeoJSON collection, supply the same file for both nodes and elements. The reader separates points and lines by geometry type. The three collections in `docs/testing/corpus/synthetic/topo-errors` exercise diagnostics for an isolated node, disconnected components and a component without prescribed pressure.
