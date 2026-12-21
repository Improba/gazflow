# Format d'import neutre par tables CSV

Un exploitant décrit son réseau, et au besoin un cas d'étude, par un dossier de fichiers CSV qu'un tableur ou un SIG sait exporter. L'importeur (`gazflow_io::v2::tables::import_dir`) produit le même `Network` et les mêmes `SimulationConditions` que le chemin GasLib (`v2::gaslib`) : le noyau ne voit pas la différence. L’API et l’interface utilisent la même bibliothèque. Le format est `gazflow-tables/1`.

## Interface et API

Dans **Outils → Importer un réseau → Tables CSV**, sélectionner les fichiers ensemble. L’interface montre la révision, le nombre de tables de données hors manifeste et les hypothèses associées aux champs vides. **Exporter les tables CSV** produit un ZIP de la révision importée, avec ses conditions stationnaires quand elles sont fournies. Décompresser les tables avant réimport. Les nominations GasLib restent dans leurs fichiers `.scn`. Le ZIP ne les transporte pas. Les conditions stationnaires des tables et les nominations sont deux objets distincts.

L’API accepte `POST /api/v2/networks/import` en multipart avec `format=tables`. Chaque nom de partie est le nom complet de la table, par exemple `nodes.csv`. Les fichiers autorisés sont énumérés dans `TablesImport` du [contrat v2](../contracts/openapi-v2.yaml). Le reçu contient `document`, un rapport `table_report` et, si un cas a été donné, `conditions`. Exemple depuis la racine du dépôt, API démarrée.

```bash
parts=(-F format=tables)
for file in docs/testing/corpus/synthetic/tables-gaslib-11/*.csv; do
  parts+=(-F "${file##*/}=@$file")
done
curl -fsS "${parts[@]}" http://localhost:3001/api/v2/networks/import > /tmp/gazflow-recu.json
id=$(jq -r '.document.network_id' /tmp/gazflow-recu.json)
jq '{base_sha256: .document.network_sha256, conditions}' /tmp/gazflow-recu.json |
  curl -fsS -H 'Content-Type: application/json' --data-binary @-     "http://localhost:3001/api/v2/networks/$id/tables" -o /tmp/gazflow-tables.zip
```

L’export vérifie l’empreinte de révision et renvoie HTTP 409 si le réseau a changé. Il conserve les grandeurs physiques en unités explicites, la latitude et la longitude en degrés, les coefficients, les points et leur ordre par courbe. L’ordre des fichiers, le séparateur et l’écriture initiale des unités peuvent changer. Le cas stationnaire est facultatif. Le ZIP des tables est distinct du [dossier de rejeu transitoire](../contracts/study-v1/README.md).

## Transmettre les minima de pression revus

Un zéro dans le fichier GasLib peut demander une interprétation explicite.
Dans le [cas des six ouvrages de GasLib-39](../science/validation/nominations/gaslib39/README.md),
une décision « zéro relatif » avec une atmosphère de 101 325 Pa
donne un minimum absolu de 101 325 Pa. Le CSV contient déjà ce minimum.

Quand la révision courante porte une telle revue, le ZIP de l’API inclut
`inlet_pressure_review.json`. Après décompression, sélectionner cette annexe
avec tous les CSV dans **Tables CSV**. En multipart, utiliser son nom de
fichier comme nom de partie. Le reçu et le détail de la révision présentent
alors une **déclaration externe**. Les pressions restent celles des tables.
Sans annexe, les anciens dossiers restent valides et la décision d’origine
ne peut pas être reconstituée. L’import de dossier par la bibliothèque
Tables et la CLI traite les CSV seuls.

L’annexe `gazflow-tables-inlet-pressure-declaration/v1` conserve l’empreinte
du .net, l’atmosphère et, par ouvrage, la valeur et l’unité d’origine,
l’interprétation et le minimum en Pa absolus. La justification libre
reste dans le dossier GasLib initial. Transmettre séparément la revue
initiale pour refaire l’import depuis le .net. Une édition du réseau
ne propage pas l’annexe depuis une révision antérieure.

Le [serveur](../../back/crates/gazflow-server/src/api/v2/network/pressure_provenance.rs)
contrôle les minima et les empreintes des CSV, manifeste et conditions
compris. Une simple réécriture des fins de ligne change l’empreinte.
En cas de refus, repartir du ZIP initial. Un dossier modifié doit faire
l’objet d’une nouvelle revue. Ces contrôles détectent des incohérences
sans authentifier l’émetteur. Dans le reçu, `applied` identifie l’annexe
par `field = inlet_pressure_review` et `source = external_declaration`.
Elle ne déclenche aucune conversion supplémentaire.

[Tests de refus et de nouvelle révision](../../back/crates/gazflow-server/tests/api_v2/pressure_review.rs) ·
[Parcours navigateur sur dix nominations](../../scripts/test-gaslib39-browser.cjs)

## Règles générales

- Un dossier, des fichiers `*.csv` aux noms fixes (liste plus bas). Un fichier CSV au nom inconnu est refusé (faute de frappe probable). Les fichiers absents sont des tables vides, sauf `manifest.csv` et `nodes.csv`.
- UTF-8 (BOM toléré). Une ligne d'en-tête, première ligne du fichier. Une ligne par objet. Pas de retour à la ligne dans une cellule. Guillemets doubles pour une cellule qui contient le séparateur, `""` pour un guillemet.
- Séparateur déclaré dans `manifest.csv` (clé `separator`, valeurs `,` `;` ou `tab`). `manifest.csv` lui-même est toujours séparé par des virgules. Séparateur décimal : le point seulement ; une virgule décimale est refusée avec un message qui le dit.
- Unités : chaque colonne numérique porte son unité dans l'en-tête, `nom[unité]`, par exemple `length[km]`, `pressure_max[bar]`. Une colonne numérique sans unité est refusée (« unité absente ») ; une unité inconnue de la grandeur aussi. Pressions absolues seulement : `barg` est refusé.
- Colonnes : leur ordre est libre. Une colonne inconnue est refusée. Une colonne facultative peut manquer ou rester vide.
- Cellule vide d'une donnée facultative : le champ reste absent du modèle. Aucune valeur n'est inventée.
- Listes de coefficients : valeurs séparées par des espaces dans une seule cellule, colonne d'unité `[gaslib]` (base polynomiale et unités du format GasLib, comme `StationEquipment`). Booléens : `true` ou `false`.
- Identifiants : uniques par table de nœuds et, pour les éléments, uniques sur l'ensemble des fichiers d'éléments. Un nœud ou un organe cité doit exister.
- Ordre des éléments dans le `Network` : celui des fichiers `pipes`, `short_pipes`, `resistors`, `valves`, `check_valves`, `regulators`, `cv_valves`, `stations`, puis celui des lignes. Il peut différer de l'ordre d'un fichier GasLib source ; les résultats ne changent qu'à l'arrondi (testé à `1e-9` sur GasLib-24).

## Unités acceptées

| Grandeur | Unités |
|---|---|
| longueur, altitude | `m`, `mm`, `km` |
| pression (absolue), écart de pression | `Pa`, `kPa`, `MPa`, `bar` |
| débit massique | `kg/s`, `kg/h`, `t/h` |
| débit réel à l’aspiration | `m3/s`, `m3/h` |
| puissance | `W`, `kW`, `MW` |
| débit volumique normal | `Nm3/s`, `Nm3/h`, `kNm3/h` (conditions du noyau : 0 °C, 101 325 Pa) |
| température | `K`, `C` |
| masse volumique normale | `kg/m3` |
| masse molaire | `kg/mol`, `g/mol`, `kg/kmol` |
| pouvoir calorifique volumique | `J/m3`, `MJ/m3`, `kWh/m3` |
| échange thermique | `W/m2/K` |
| vitesse de rotation | `1/s`, `1/min` |
| énergie massique (PCI du combustible) | `J/kg`, `kJ/kg`, `MJ/kg` |
| couple, volume | `Nm`, `kNm` ; `m3` |
| angle | `deg` |
| sans dimension | `1` ; coefficient de débit `Cv` ; diamètre de dimensionnement `mm` ou `m` |
| statisme, perte quadratique | `Pa/(kg/s)`, `Pa/(kg/s)^2` |

## Fichiers du réseau

`manifest.csv` : colonnes `key,value`. Clés : `format` (= `gazflow-tables/1`), `separator`, `description` (libre, facultative).

`nodes.csv` (obligatoire) : `id`, `role` (`entry`, `exit`, `interior`), `elevation[m]`, `longitude[deg]` et `latitude[deg]` (ensemble ou aucune), `pressure_min`, `pressure_max` (bornes techniques), `injection_min`, `injection_max` (bornes de débit massique, signe injection : un soutirage est négatif).

Éléments, chacun avec `id`, `from`, `to` et les bornes de débit `flow_min`, `flow_max` (débit massique, positif de `from` vers `to`) :

| Fichier | Colonnes propres |
|---|---|
| `pipes.csv` | `length`, `diameter`, `roughness` (obligatoires), `pressure_max`, `heat_transfer[W/m2/K]` |
| `short_pipes.csv`, `check_valves.csv` | aucune |
| `valves.csv` | `max_differential` |
| `resistors.csv` | `model` (`drag` : `zeta[1]`, `diameter` ; `fixed_loss` : `pressure_loss`) |
| `regulators.csv` | limites de station (ci-dessous), `differential_min`, `differential_max`, `pressure_set`, `gas_preheater_existing`, `open_loss_{inlet,outlet}_reference_flow` et `_source`, `open_loss_quadratic` |
| `cv_valves.csv` | `cv[Cv]`, `sizing_diameter`, `sizing_{forward,reverse}_{x_t,x_tp,piping_factor}[1]` (dimensionnement tout ou rien, sens direct obligatoire) |
| `stations.csv` | limites de station, `fuel_gas_node`, `gas_cooler_existing`, `equipment` (obligatoire), `bypass_characteristic` (`native_check_valve`, `gaslib_open_valve`), `recycle_installed` |

Limites de station et de régulateur : `inlet_loss_diameter`, `inlet_loss_drag_factor`, `inlet_loss_pressure`, les trois mêmes en `outlet_`, `inlet_min_pressure`, `outlet_max_pressure`, `internal_bypass_required`.

Équipement des stations, avec coefficients et mesures tabulées

- `compressors.csv` : `station`, `id`, `drive`, `kind` (`turbo` ou `piston`), `speed_min`, `speed_max` ; turbo : `head_coefficients[gaslib]` (9), `efficiency_coefficients[gaslib]` (9), `surge_coefficients[gaslib]` (3), `choke_coefficients[gaslib]` (3), `choke_efficiency` ; piston : `operating_volume[m3]`, `max_torque`, `max_compression_ratio`, `adiabatic_efficiency`, `additional_volume_flow_reduction`. Une colonne de l'autre type sur une ligne est refusée.
- `drives.csv` : `station`, `id`, `kind` (`gas_turbine`, `gas_driven_motor`, `electric_motor`), `power_coefficients[gaslib]`, `energy_rate_coefficients[gaslib]`.
- `configurations.csv` : `station`, `configuration`, `stage[1]`, `compressor`, `nominal_speed`. Une ligne par machine ; les lignes d'un même étage ont le même numéro.
- `equipment=true` exige au moins une machine ; les machines d'une station dont `equipment=false` sont refusées.

Gaz des entrées (le gaz n'est pas porté par le cas : il appartient à l'entrée) :

- `gas_sources.csv` : `node` (rôle `entry`), `temperature`, `normal_density`, `molar_mass`, `pseudocritical_pressure`, `pseudocritical_temperature`, `calorific_value`, `heat_capacity_coefficients[gaslib]` (A, B, C de `cp molaire = A + B·T + C·T²`, J/(mol·K)). Ce sont les grandeurs globales de `quality::GlobalGas` ; une source qui les porte toutes se transporte en gaz global.
- `gas_compositions.csv` : `node`, `component` (noms du noyau, `methane`, `nitrogen`, `carbon_dioxide`, …), `mole_fraction[1]` ; somme égale à 1 à `1e-12`. Composition et grandeurs globales peuvent coexister sur une même entrée, comme dans `GasSource`.

### Points de mesure des machines

Les tables facultatives complètent les coefficients sans les ajuster. Une ligne décrit un point. Une référence absente de la station est rejetée. Les puissances ne sont pas des énergies.

| Table | Colonnes en unités d’export |
|---|---|
| `compressor_points.csv` | `station`, `compressor`, `curve` (`characteristic` ou `surge_line`), `speed[1/s]`, `inlet_flow[m3/s]`, `adiabatic_head[J/kg]`, `efficiency[1]` facultatif |
| `drive_power.csv` | `station`, `drive`, `speed[1/s]`, `ambient_temperature[K]` facultatif, `max_power[W]` |
| `drive_consumption.csv` | `station`, `drive`, `compressor_power[W]`, `fuel_consumption[W]` |

Les trois puissances mesurées (`max_power`, `compressor_power` et `fuel_consumption`) sont positives ou nulles. Une valeur négative interdit l’import et la réexportation. Les axes des caractéristiques restent signés. Les espaces à l’intérieur des guillemets d’un identifiant sont significatifs et conservés lors d’un aller-retour.

Un débit d’aspiration dépend des conditions locales. Une valeur en `Nm3/h` ne peut pas remplir `inlet_flow`. L’essai des tables vérifie la conservation des données. La qualification des lois de machine en simulation requiert des essais distincts.

## Fichiers du cas (facultatifs)

Sans aucun fichier de cas, l'importeur rend le réseau seul (`has_case = false`). Dès qu'un fichier de cas existe, `Network::validate_simulation` contrôle le cas.

- `boundary.csv` : `node`, `pressure`, `mass_injection` (positive à l'injection, négative au soutirage), `normal_volume_injection` (même signe ; exclusif de `mass_injection`). Au moins une valeur par ligne.
- `station_commands.csv` : `station`, `command` (`stopped`, `forced_bypass`, `in_service`), `bypass_direction` (`forward`, `backward`, indépendant de la commande), `configuration`, une seule consigne parmi `setpoint_outlet_pressure`, `setpoint_inlet_pressure`, `setpoint_inlet_mass_flow`, `setpoint_pressure_ratio`, `setpoint_speed` (avec `setpoint_machine`), puis `load_sharing[1]`, `ambient_temperature`, `fuel_lhv`, `cooler_setpoint`, `ramp_fraction[1]`. Les paramètres de service sont refusés pour `stopped` et `forced_bypass`.
- `station_fixed_speeds.csv` (`station`, `machine`, `speed`) et `station_electric_efficiency.csv` (`station`, `drive`, `efficiency[1]`) : vitesses imposées et rendements électriques d'une station en service.
- `regulator_commands.csv` : `regulator` (régulateur ou vanne Cv), `command` (`in_service`, `forced_bypass`, `directed_bypass`, `forced_closed`, `effective_cv`), `direction`, `pressure_setpoint`, `flow_setpoint`, `max_flow`, `droop[Pa/(kg/s)]`, `inlet_pressure_setpoint`, `min_inlet_pressure`, `max_outlet_pressure`, `cv[Cv]`. Les colonnes sans objet pour la commande sont refusées.
- `closed_elements.csv` : `element`.

## Erreurs et compte rendu

Toute erreur est un `TableError` : fichier, ligne physique (l'en-tête est la ligne 1), colonne, message ; par exemple `pipes.csv:3: colonne to: nœud inconnu "zz" (absent de nodes.csv)`. Les erreurs d'en-tête (unité absente, colonne inconnue) portent la ligne 1. Les contrôles du noyau (`Network::validate`, `validate_simulation`) sont rattachés à la ligne qui a défini l'objet, avec le champ du noyau dans le message. Sont refusés : identifiant inconnu ou en double, unité absente ou inconnue, valeur non numérique ou non finie, valeur hors domaine, colonne ou fichier inconnu, cellule obligatoire vide, séparateur de manifeste inconnu.

`ImportReport` liste les fichiers lus (nombre de lignes), le séparateur, et les **hypothèses** : pour chaque colonne laissée vide dont l'absence a un sens pour le modèle (borne non appliquée, perte non déclarée, `ramp_fraction` absent équivalent à 1), les lignes concernées et la signification. Deux défauts existent et sont dits comme tels : `droop` absent d'une commande de régulateur en service vaut 0 Pa/(kg/s) ; les débits volumiques normaux utilisent les conditions de référence du noyau. Binaire : `cargo run -p gazflow-io --bin tables-import -- DOSSIER` imprime le compte rendu en JSON.

## Export GasLib vers tables

`gazflow_io::v2::tables::export_dir(network, conditions, dossier)` écrit un `Network` (et des conditions) dans ce format, en SI, avec un séparateur `,`. Les nombres sont écrits à la représentation la plus courte qui se relit à l'identique : `import_dir(export_dir(x))` redonne `x` bit à bit, à l'ordre des éléments près. Ce que le format ne porte pas est refusé avec une erreur `NotCarried`, jamais abandonné. Binaire : `gaslib-to-tables NET [CS] DOSSIER --density KG_M3 [--scn SCN] [--pressure NOEUD=BAR]...` ; la masse volumique normale commune sert à convertir les enveloppes en volume des fichiers GasLib, et reste une hypothèse d'étude.

## Exemples et tests

- `docs/testing/corpus/synthetic/tables-three-nodes/` : le réseau du cas de validation `v4_pandapipes_three_nodes` (séparateur `;`, longueurs en km, pression en bar). L'import est égal au cas JSON et donne le même stationnaire à `1e-14` relatif.
- `docs/testing/corpus/synthetic/tables-gaslib-11/` : GasLib-11 exporté par `gaslib-to-tables`, avec les conditions de l'étude `stations/gaslib11-service.json` (deux stations en service sous consigne de vitesse). Même réseau, mêmes conditions, même stationnaire (`1e-9`).
- `back/crates/gazflow-io/tests/tables_import.rs` : exemples, aller-retour sur GasLib-11 et 24 (cas de service), 40 (réseau), réseau synthétique couvrant tous les types d'éléments et de commandes, aller-retour GasLib-135 (caractéristiques tabulées), erreurs localisées.

## Ce que le format ne porte pas

Voir aussi [limitations](../science/limitations.md).

- Équation d'état, loi de frottement, viscosité, température du gaz du calcul, tolérances : ce sont des options du calcul, pas des données du réseau.
- Pressions relatives (`barg`), débits volumiques aux frontières à d’autres conditions que les conditions normales du noyau, débits en énergie.
- Conversion d'un débit volumique de borne en débit massique : les bornes se donnent en débit massique ; la masse volumique est à fournir par l'utilisateur.
- Profils temporels, événements, scénarios transitoires : le cas décrit un état stationnaire.
- Géométrie de conduite détaillée (profil d'altitude le long d'une conduite, discrétisation) et tout champ cartographique autre que les coordonnées des nœuds ; pour une couche SIG, voir l'[import cartographique](cartographic-import.md).
- Mélanges de gaz à plusieurs sources au-delà de ce que `GasSource` porte ; injections de gaz repris d'une source voisine (`injection_gas`).
- Entrées multiples par fichier, formats Excel natifs, encodages autres qu'UTF-8.
