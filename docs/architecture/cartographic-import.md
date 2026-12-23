# Import cartographique v2

Le service HTTP v2 accepte deux couches dans `POST /api/v2/networks/import` sous la forme multipart `format=cartography`, `mapping` (JSON), `nodes` et `edges`. Chaque couche Shapefile est une archive ZIP avec son fichier `.shp` et les fichiers associés. Le reçu contient la topologie validée, les conditions initiales déclarées dans les couches et les valeurs appliquées par l’import.


L'importeur lit une couche de nœuds et une couche d'éléments. Il produit le réseau v2, les pressions et débits imposés, les systèmes de coordonnées utilisés et un journal des valeurs fournies par le mapping ou calculées sur la géométrie. Les bornes techniques de pression et de débit restent distinctes des conditions imposées. Le module `gazflow_io::v2::cartography::import` et le binaire `cartography-import` utilisent le même lecteur.

Depuis la racine de GazFlow, placer les trois fichiers dans `back/dat` et lancer dans Docker :

```sh
docker compose run --rm --no-deps -T back cargo run -p gazflow-io --bin cartography-import -- dat/mapping.yaml dat/nodes.geojson dat/edges.geojson
```

Le mapping suivant convient à une couche de points et une couche de conduites. Le journal enregistre la rugosité déclarée pour chaque conduite qui l'utilise. Le calcul de la longueur parcourt tous les sommets transformés sur l'ellipsoïde WGS84. Une longueur présente dans l'attribut cartographique est prioritaire.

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

- **Colonnes.** Les noms sous `fields` désignent les propriétés du réseau. `field` désigne la colonne du fichier, `values` traduit les catégories, `default` fixe explicitement une valeur de remplacement. Une erreur de format dans une colonne renseignée est signalée. Les identifiants texte gardent leur graphie, y compris les zéros initiaux. Un entier numérique tel que `12.0` devient `12`. Un identifiant numérique fractionnaire doit être fourni comme texte.
- **Unités.** Les longueurs acceptent `m`, `mm` et `km`. Les pressions absolues acceptent `Pa_abs`, `kPa_abs` et `bar_abs`. Les pressions relatives `Pa_g` et `bar_g` exigent une pression atmosphérique positive en Pa absolus dans le mapping. Les différences de pression acceptent `Pa`, `kPa` et `bar`. Les débits massiques acceptent `kg/s` et `kg/h`.
- **CSV.** Choisir `format: csv`. Désigner les colonnes de coordonnées avec `x` et `y`, ou une colonne de géométrie avec `wkt` au niveau de chaque couche. Pour un tableau sans géométrie, fournir la longueur mesurée ou une valeur explicitement déclarée.
- **Shapefile.** Choisir `format: shapefile` et passer les deux fichiers `.shp` accompagnés de leurs fichiers associés. Le lecteur confronte le système de référence déclaré dans le mapping au `.prj` lorsqu'ils sont tous deux présents. Il signale les désaccords. L'ordre des coordonnées de fichier est toujours x puis y. Une géométrie multipartie doit former une ligne continue dans l'ordre donné.
- **Conditions.** `pressure` et `injection` représentent des conditions de simulation. Une colonne de condition ou de borne déclarée avec `optional: true` peut être vide pour les nœuds sans cette condition. `min_pressure`, `max_pressure`, `min_flow`, `max_flow` représentent des bornes. Un réseau topologiquement valide peut encore nécessiter une condition de pression avant sa simulation.

Le lecteur de shapefiles suit la [spécification ESRI](https://www.esri.com/content/dam/esrisites/sitecore-archive/Files/Pdfs/library/whitepapers/pdfs/shapefile.pdf) et n’a pas besoin de GDAL. Il lit les points et les polylignes, avec ou sans Z et M, et l’encodage déclaré par le fichier `.cpg` ou par la table `.dbf`. La colonne `wkt` d’un CSV accepte `POINT`, `LINESTRING` et `MULTILINESTRING`. La reprojection et la longueur géodésique utilisent PROJ par pyproj, seule dépendance Python, installée dans les images du dépôt, avec le paquet `.deb` et dans l’installateur Windows. Les tests comparent la lecture à des fichiers écrits par GDAL. [Calcul géodésique PROJ](https://proj.org/en/stable/geodesic.html)

Pour une collection GeoJSON mixte, passer le même fichier en argument nœuds et éléments. Le lecteur répartit les points et les lignes selon leur type géométrique. Les trois collections de `docs/testing/corpus/synthetic/topo-errors` exercent le diagnostic d'un nœud isolé, de composantes disjointes et d'une composante sans pression imposée.
