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

Les conversions d’unités utilisent la [Brochure sur le SI, BIPM](https://www.bipm.org/en/publications/si-brochure). Le débit normal par défaut se rapporte à 273,15 K et 101 325 Pa (plan §3.2). Un débit à 15 °C porte sa propre référence et se note Sm³/s. Pour une entrée GasLib, la conversion en masse utilise la masse volumique de référence déclarée par la source. La confirmation des conditions des archives GasLib relève de L3.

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
