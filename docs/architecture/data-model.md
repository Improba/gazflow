# Modèle de données du réseau v2

`gazflow_core::network::Network` contient les nœuds, les éléments orientés et les données de gaz indexées par identifiant de source. L’API de calcul valide la structure, puis prend des `SimulationConditions` explicites. Le lecteur GasLib v2 est exposé sous `gazflow_io::v2::gaslib`. Les modules v1 continuent de servir les points d’entrée de production jusqu’à la bascule prévue en L11.

Un `controlValve` GasLib peut porter une consigne de sortie locale (`pressureSet`) ou des limites de différentiel. Le modèle garde la première dans `Regulator.pressure_set_pa_abs` en Pa absolus et les secondes dans `differential_bounds_pa` en Pa. Les deux représentations s’excluent selon le schéma XML. [Conditions de référence](../science/model/00-conventions.md)

## Topologie et conditions aux limites

| Objet | Champs principaux |
|---|---|
| `Node` | Identifiant stable, rôle `entry`, `exit` ou `interior`, altitude signée en mètres, coordonnées WGS84 facultatives, bornes techniques de pression et de débit massique |
| `Link` | Identifiant et orientation déclarée `from` → `to`, bornes de débit massique |
| `GasSource` | Température du gaz en K, masse volumique de référence en kg/m³, masse molaire en kg/mol, pseudo-critiques, valeur calorifique volumique en J/m³, coefficients calorifiques ou fractions molaires déclarées |
| `SimulationConditions` | Pressions imposées en Pa absolus, injections massiques signées en kg/s et éléments fermés déclarés |
| `Nomination` | Débits imposés ou bornés en unités source, bornes de pression et de contrat en Pa absolus, propriétés du gaz entrant et données thermiques de conduite éventuellement fournies par le scénario |

Chaque variante d’`Element` possède les paramètres de l’organe. `Pipe` porte longueur, diamètre, rugosité, pression maximale et conductance thermique éventuelle. `ShortPipe` et `CheckValve` portent la liaison. `Valve` peut porter un différentiel maximal. `Resistor` porte soit ζ et un diamètre, soit une perte fixe. `Regulator` et `CompressorStation` portent leurs pertes, limites et données de by-pass. `CvValve` porte le coefficient Cv. Les stations peuvent inclure leurs machines, entraînements et configurations déclarées.

`Network::validate` vérifie les identifiants, les références, les boucles sur soi, la topologie connexe, la géométrie et les bornes. `Network::validate_simulation` vérifie en plus que chaque composante après fermeture des éléments sélectionnés possède une pression imposée. L’erreur expose l’identifiant et le champ rejetés.

## Correspondance GasLib

| Champ GasLib | Représentation v2 |
|---|---|
| `.net` `height`, `pressureMin`, `pressureMax` | Altitude en m et bornes en Pa absolus |
| `.net` `flowMin`, `flowMax` | Valeurs et unités déclarées dans `GasLibNetwork::declared_flow_bounds` |
| `.net` `normDensity`, `molarMass`, `gasTemperature`, `calorificValue` | Masse volumique de référence, masse molaire, température d’entrée, valeur calorifique volumique |
| `.net` `pseudocriticalPressure`, `pseudocriticalTemperature`, `coefficient-{A,B,C}-heatCapacity` | Pseudo-critiques en SI, triplet dans la convention GasLib |
| `.net` `length`, `diameter`, `roughness`, `heatTransferCoefficient`, `pressureMax` | Géométrie en m, coefficient en W/(m²·K), limite en Pa absolus |
| `.net` `dragFactor`, `diameter` ou `pressureLoss` | Modèle de résistance ζ sans unité avec section de passage, ou perte fixe en Pa |
| `.net` `pressureLossIn/Out`, `dragFactorIn/Out`, `diameterIn/Out` | Pertes et paramètres de chaque extrémité d’organe actif |
| `.net` `pressureInMin`, `pressureOutMax`, `pressureDifferentialMin/Max`, `internalBypassRequired` | Limites absolues, limites de différence en Pa, exigence de by-pass déclarée |
| `.net` `fuelGasVertex`, `gasCoolerExisting`, `gasPreheaterExisting` | Nœud de prélèvement du carburant et présence du refroidisseur ou réchauffeur |
| `.cs` turbocompresseur, piston, entraînement | Vitesses en s⁻¹, débits à l’aspiration en m³/s, hauteurs en J/kg, couples en N·m, volumes en m³, puissances en W |
| `.cs` coefficients, points et configurations | Coefficients dans leur base d’origine GasLib, points de mesure convertis en SI, ordre série et liste des unités par étage parallèle |
| `.scn` `flow`, `power`, `pressure`, `contractPressureMin/Max` | Bornes déclarées, débit ou puissance fixé si les bornes de même dimension sont identiques, enveloppes techniques et contractuelles séparées |
| `.scn` `soilTemperature` et propriétés gaz aux frontières | Température globale ou par conduite, propriétés de source spécifiques à la nomination |

Les valeurs dimensionnées utilisent les unités déclarées et, lorsque l’attribut est omis, le défaut publié du type XSD. Ainsi, le défaut d’un débit technique `.net` est `1000m_cube_per_hour`, celui de `flow` dans `.scn` est `m_cube_per_s`, et le type pression emploie `barg`. Un identifiant d’unité inconnu produit une erreur. `ReadOptions::benchmark()` déclare 101 325 Pa comme référence atmosphérique de conversion. Les variantes `*_with_options` acceptent une référence locale fournie par l’appelant. [Schémas GasLib](https://gaslib.zib.de/documentation.html)

`gaslib::load_case` reçoit les chemins `.net`, `.cs` et `.scn` explicitement. Les identifiants des stations, des nœuds nominés et des conduites décrites par le scénario sont vérifiés sur le réseau choisi. L’ordre des fichiers dans un dossier ne participe pas à la sélection. `Nomination::to_simulation_conditions` exige une pression de référence fournie par l’appelant et des débits fixés pour les frontières nominées en débit. Une enveloppe de pression reste une contrainte distincte.

## Conversion des débits de référence

`GasLibNetwork::to_mass_flow_network` convertit les bornes techniques et `Nomination::to_mass_flows` convertit les limites et consignes de scénario. Pour un débit normal, la conversion utilise `ṁ = ρ₀ Q₀` avec `Q₀` en m³/s. Le lecteur utilise d’abord une surcharge explicite par identifiant, puis la densité locale déclarée dans le scénario ou le réseau. Pour une frontière sans valeur locale, il utilise la densité commune fournie par l’appelant ou, si toutes les sources déclarent exactement la même densité, cette valeur commune. Les soutirages deviennent négatifs et leurs bornes sont réordonnées en conséquence. [Schmidt et al., §2.2.4](https://doi.org/10.3390/data2040040)

Cas minimal tiré de la difficulté rencontrée sur GasLib-4197. Deux sources déclarent 0,80 et 0,90 kg/m³. Un scénario impose à la sortie 2 m³/s. La lecture conserve cette consigne et la conversion demande une densité pour `exit.flow`. Fournir `FlowDensities.by_id_kg_m3["exit"] = 0.82` donne une injection de −1,64 kg/s. Le même mécanisme accepte une densité de référence commune déclarée par l’appelant. Une consigne en puissance reste disponible dans son unité pour une conversion énergétique explicite.

Voir le [guide des imports cartographiques](cartographic-import.md) et les [conventions du noyau](../science/model/00-conventions.md).

## Cas de validation

`gazflow_io::v2::validation_case` lit et écrit `input.network` dans une enveloppe `validation-case/v1`. Le réseau des cas passifs peut omettre le rôle d’un nœud. Un nœud explicitement présent dans `gas_sources` prend alors le rôle `entry`, les autres le rôle `interior`. L’EOS globale du cas fournit la référence aux déclarations des gaz d’entrée. Le lecteur signale une EOS locale incompatible ou un champ réseau contenant des données que le modèle ne peut pas conserver.

`read_simulation` vérifie les pressions imposées de `input.boundary_conditions`. `write_network` conserve les conditions aux limites, les options et les comparaisons du document fourni. Un aller-retour du réseau GasLib-582 vérifie la conservation des données des organes et des sources.
