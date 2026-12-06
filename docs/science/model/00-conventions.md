# Conventions du noyau v2

Les constructeurs et accesseurs de `gazflow_core::units` nomment l’unité. La pression interne est absolue et strictement positive. La conversion d’une pression relative demande la pression atmosphérique locale. Ainsi, 2,50 barg avec une atmosphère à 0,82 bar donnent 3,32 bar absolus.

| Grandeur | Représentation interne | Convention |
|---|---|---|
| Pression | Pa | 1 bar vaut 100 000 Pa. |
| Température | K | 0 °C vaut 273,15 K. Le zéro absolu est exclu du domaine gaz. |
| Débit massique | kg/s | Positif de l’origine vers l’extrémité de l’élément. |
| Injection nodale | kg/s | Positive à l’entrée dans le réseau. |
| Distance | m | Valeur finie et positive ou nulle. L’élément impose ses bornes géométriques. |
| Composition | fraction molaire | La vérification de la somme des fractions relève de L2. |
| Débit volumique de référence | m³/s | La valeur signée voyage avec la température et la pression de référence. |

Les conversions d’unités utilisent la [Brochure sur le SI, BIPM](https://www.bipm.org/en/publications/si-brochure). Le débit normal par défaut se rapporte à 273,15 K et 101 325 Pa (plan §3.2). Un débit à 15 °C porte sa propre référence et se note Sm³/s.

## Débits normaux et données GasLib

La référence de la formulation GasLib publiée pour les nominations est de **273,15 K et 101 325 Pa**, avec `Q₀ = ṁ/ρ₀`. Schmidt et al. précise que les débits des fichiers `.net` et `.scn` sont des volumes normaux et que la conservation peut s’écrire en volume lorsque la masse volumique normale est uniforme. [Pfetsch et al., §2, p. 4](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4) · [Schmidt et al., §2.2.4](https://doi.org/10.3390/data2040040)

Les valeurs `normDensity = 0,785 kg/m³` et `molarMass = 18,5674 kg/kmol` de GasLib-11 donnent environ 288 K si on déduit une température au moyen de l’équation du gaz parfait à 101 325 Pa. Cette inférence dépend du choix de l’équation d’état. La conversion du fichier utilise la valeur de `normDensity` effectivement déclarée. Pour un réseau à densités multiples, la conversion des enveloppes volumiques en bornes massiques demande une densité explicite. Une consigne fixe de soutirage peut rester en volume normal et utiliser la densité du mélange calculée par la qualité stationnaire. [Modèle de données](../../architecture/data-model.md#conversion-des-débits-de-référence) · [Calcul de qualité](06-quality-energy.md#pcs-wobbe-et-nominations)

La référence atmosphérique de conversion de `barg` est un paramètre distinct de la référence volumique. Le schéma GasLib indique le choix d’unité par défaut. GazFlow expose la convention de benchmark à 101 325 Pa et permet de fournir une pression atmosphérique locale. [Documentation des schémas GasLib](https://gaslib.zib.de/documentation.html)

## Options sérialisées

| Champ | Défaut L1 | Sens |
|---|---|---|
| `eos` | `gerg2008` | Équation d’état demandée. Les propriétés arrivent en L2. |
| `friction` | `colebrook_white` | Loi de frottement demandée. |
| `convective_term` | `false` | Terme convectif de quantité de mouvement. |
| `thermal` | `false` | Couplage hydraulique et thermique. |
| `quality` | `false` | Transport de la composition. |
| `reference_conditions` | 273,15 K, 101 325 Pa | Température et pression absolue pour le volume de référence. |
| `relative_tolerance` | 10⁻⁸ | Seuil sur les équations d’élément et la norme du pas après mise à l’échelle (§5.1). |
| `continuity_tolerance` | 10⁻¹² | Seuil relatif propre à la continuité (§4.3). |
| `max_iterations` | 80 | Budget numérique par résolution non linéaire. |
| `integrator` | `implicit_euler` | Intégrateur initial du plan. L’implémentation et l’arbitrage d’ordre 2 relèvent de L6. |
| `step_control.adaptive` | `true` | Autorise l’adaptation du pas au bilan d’erreur. |
| `step_control.min_seconds` | 0,1 s | Borne numérique inférieure demandée. Le maillage apporte une contrainte distincte en L6. |
| `step_control.max_seconds` | 300 s | Borne numérique supérieure demandée. |
| `step_control.max_step_ratio` | 2 | Rapport maximal de deux pas successifs. |
| `step_control.relative_tolerance` | 10⁻⁴ | Erreur relative locale autorisée. |
| `step_control.absolute_density_kg_m3` | 10⁻⁶ kg/m³ | Échelle absolue d’erreur locale sur la densité. |
| `step_control.absolute_flow_kg_s` | 10⁻⁶ kg/s | Échelle absolue d’erreur locale sur le débit. |

Les valeurs du contrôleur sont des paramètres numériques initiaux. Leur validation pour un régime physique donné appartient à L6. Les options utilisées sont présentes en entier dans l’estampille de chaque calcul. L’estampille porte aussi la version de la caisse de calcul, le mode d’évaluation de l’EOS et deux empreintes SHA-256 distinctes. L’appelant fournit les octets canoniques du réseau et des conditions aux limites.

Un résultat `Solution` porte les trois normes de convergence, le nombre d’itérations et l’équation la plus éloignée de sa cible. Une norme non finie, négative ou supérieure à son seuil produit `NotConverged`. Une topologie ou une condition aux limites mal posée produit `IllPosed` avec les objets concernés. Les tests de ces contrats se trouvent dans `back/crates/gazflow-core/tests/foundations.rs`.

### Consigne locale de régulateur GasLib

Dans `Gas.xsd`, le type `controlValveType` permet un régulateur local avec `pressureSet` ou un régulateur commandé dans un intervalle de différentiels. L’import conserve la consigne locale dans `pressure_set_pa_abs`. Une valeur en barg emploie la référence atmosphérique de l’import. La présence simultanée d’une consigne locale et de bornes différentielles déclenche une erreur qui nomme le régulateur. [Schémas GasLib](https://gaslib.zib.de/format.html)
