# Conventions du noyau v2

Les constructeurs et accesseurs de `gazflow_core::units` nomment l’unité. La pression interne est absolue et strictement positive. La conversion d’une pression relative demande la pression atmosphérique locale. Ainsi, 2,50 barg avec une atmosphère à 0,82 bar donnent 3,32 bar absolus.

| Grandeur | Représentation interne | Convention |
|---|---|---|
| Pression | Pa | 1 bar vaut 100 000 Pa. |
| Température | K | 0 °C vaut 273,15 K. Le zéro absolu est exclu du domaine gaz. |
| Débit massique | kg/s | Positif de l’origine vers l’extrémité de l’élément. |
| Injection nodale | kg/s | Positive à l’entrée dans le réseau. |
| Distance | m | Valeur finie et positive ou nulle. L’élément impose ses bornes géométriques. |
| Composition | fraction molaire | Les [21 fractions molaires](01-gas.md) doivent avoir une somme égale à 1 à 10⁻¹² près. |
| Débit volumique de référence | m³/s | La valeur signée voyage avec la température et la pression de référence. |

Les conversions d’unités utilisent la [Brochure sur le SI, BIPM](https://www.bipm.org/en/publications/si-brochure). Le débit normal par défaut se rapporte à 273,15 K et 101 325 Pa (plan §3.2). Un débit à 15 °C porte sa propre référence et se note Sm³/s.

## Débits normaux et données GasLib

La référence de la formulation GasLib publiée pour les nominations est de **273,15 K et 101 325 Pa**, avec `Q₀ = ṁ/ρ₀`. Schmidt et al. précisent que les débits des fichiers `.net` et `.scn` sont des volumes normaux et que la conservation peut s’écrire en volume lorsque la masse volumique normale est uniforme. [Pfetsch et al., §2, p. 4](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4) · [Schmidt et al., §2.2.4](https://doi.org/10.3390/data2040040)

Les valeurs `normDensity = 0,785 kg/m³` et `molarMass = 18,5674 kg/kmol` de GasLib-11 donnent environ 288 K si on déduit une température au moyen de l’équation du gaz parfait à 101 325 Pa. Cette inférence dépend du choix de l’équation d’état. La conversion du fichier utilise la valeur de `normDensity` effectivement déclarée. Pour un réseau à densités multiples, la conversion des enveloppes volumiques en bornes massiques demande une densité explicite. Une consigne fixe de soutirage peut rester en volume normal et utiliser la densité du mélange calculée par la qualité stationnaire. [Modèle de données](../../architecture/data-model.md#conversion-des-débits-de-référence) · [Calcul de qualité](06-quality-energy.md#pcs-wobbe-et-nominations)

La référence atmosphérique de conversion de `barg` est un paramètre distinct de la référence volumique. Le schéma GasLib indique le choix d’unité par défaut. GazFlow expose la convention de benchmark à 101 325 Pa et permet de fournir une pression atmosphérique locale. [Documentation des schémas GasLib](https://gaslib.zib.de/documentation.html)

## Options sérialisées

Les valeurs suivantes sont celles du [noyau Rust](../../../back/crates/gazflow-core/src/options.rs).
Dans une structure d’options, un champ omis prend sa valeur par défaut.
Les champs inconnus sont refusés. Les [unités et conditions de référence](../../../back/crates/gazflow-core/src/units.rs)
s’appliquent aussi aux valeurs explicites.

| Champ de `model_options` | Défaut | Sens |
|---|---|---|
| `eos` | `gerg2008` | [Équation d’état](01-gas.md) du gaz. |
| `friction` | `colebrook_white` | Loi de frottement demandée. |
| `convective_term` | `false` | Terme convectif de quantité de mouvement. |
| `thermal` | `false` | Couplage hydraulique et thermique. |
| `quality` | `false` | Transport de la composition. |
| `pipe_storage` | `thermal_relaxation` | Loi de stockage des conduites en transitoire : `thermal_relaxation` (écart de température du gaz relaxé vers la paroi avec un temps d'échange calculé : `c_s` pour une variation rapide, `c_T` pour une variation lente), `isothermal` (célérité `c_T`) ou `isentropic` (limite sans échange, origine fixe, refusée avec `thermal`). Avec `thermal`, la relaxation suit l'échange du modèle thermique de l'étude, à partir de la température des lots ([thermique couplée](02-pipe.md#thermique-couplée)). L'estampille nomme toujours la loi, `isothermal` compris ; une estampille sans ce champ, antérieure à la relaxation par défaut, désigne un stockage isotherme. Hors de l'estampille, une entrée sérialisée omet la loi par défaut ; le dossier d'étude la nomme toujours, et une requête archivée sans ce champ est relue comme isotherme. [Stockage à relaxation thermique](02-pipe.md#stockage-à-relaxation-thermique) |
| `reference_conditions` | 273,15 K, 101 325 Pa | Température et pression absolue pour le volume de référence. |

| Champ de `solver_options` | Défaut | Sens |
|---|---|---|
| `relative_tolerance` | 10⁻⁸ | Seuil sur les équations d’élément et la norme du pas après mise à l’échelle (§5.1). |
| `continuity_tolerance` | 10⁻¹² | Seuil relatif propre à la continuité (§4.3). |
| `ncp_switch_residual` | 10⁻⁴ | Seuil de passage de Fischer-Burmeister à la forme par minimum ou projection. |
| `max_iterations` | 80 | Budget numérique par résolution non linéaire. |
| `integrator` | `implicit_euler` | Euler implicite. L’option `tr_bdf2` sélectionne deux étages implicites. |
| `step_control.adaptive` | `true` | Autorise l’adaptation du pas au bilan d’erreur. |
| `step_control.min_seconds` | 0,1 s | Borne numérique inférieure demandée. Le [plancher inverse de Courant](07-numerics.md#premier-pas-transitoire-euler) dépend du maillage. |
| `step_control.max_seconds` | 300 s | Borne numérique supérieure demandée. |
| `step_control.max_step_ratio` | 2 | Limite du rapport de pas au premier essai, sous réserve du plancher physique. Une réduction après rejet peut aller au-delà. |
| `step_control.relative_tolerance` | 10⁻⁴ | Erreur relative locale autorisée. |
| `step_control.absolute_density_kg_m3` | 10⁻⁶ kg/m³ | Échelle absolue d’erreur locale sur la densité. |
| `step_control.absolute_flow_kg_s` | 10⁻⁶ kg/s | Échelle absolue d’erreur locale sur le débit. |
| `step_control.absolute_temperature_k` | 10⁻³ K | Échelle absolue d’erreur locale sur les températures du gaz, de la paroi et du sol suivies par la thermique. |
| `step_control.error_estimator` | `step_doubling` | Doublement du pas. L’option `embedded` exige les conditions du [contrôle adaptatif TR-BDF2](07-numerics.md#calendrier-et-contrôle-du-pas) pour être utilisée. |
| `composition_coupling` | `predicted` | L’hydraulique lit la composition et la température [prédites à la date de chaque étage](06a-transient-quality-coupling.md#prédire-la-composition), puis corrigées avec les débits résolus. L’option `lagged` garde celles du dernier état accepté et sert à rejouer d’anciens calculs. |

Les tolérances et les durées sont finies et strictement positives.
Le maximum de durée doit atteindre au moins le minimum. Le rapport maximal
est fini et supérieur ou égal à 1. Le nombre maximal d’itérations est non nul.

L’[estampille `ModelStamp`](../../../back/crates/gazflow-core/src/result.rs)
conserve les options du modèle et du solveur, la version de `gazflow-core`,
le mode d’évaluation de l’EOS et deux empreintes SHA-256 distinctes du réseau
et des conditions aux limites. À la sérialisation, l’absence du champ
`step_control.error_estimator` signifie `step_doubling`. Le champ
`composition_coupling` est toujours écrit. Son absence désigne un calcul
antérieur à la prédiction, donc `lagged`. La lecture d’une estampille et le
[rejeu d’un dossier historique](../../contracts/study-v1/README.md#lecture-des-versions-antérieures)
appliquent cette convention. Une nouvelle requête qui omet ce champ utilise
`predicted`.

Voici la représentation JSON de `SolverOptions::default()`.

<!-- solver-defaults -->
```json
{
  "relative_tolerance": 1e-8,
  "continuity_tolerance": 1e-12,
  "ncp_switch_residual": 1e-4,
  "max_iterations": 80,
  "integrator": "implicit_euler",
  "step_control": {
    "adaptive": true,
    "min_seconds": 0.1,
    "max_seconds": 300.0,
    "max_step_ratio": 2.0,
    "relative_tolerance": 1e-4,
    "absolute_density_kg_m3": 1e-6,
    "absolute_flow_kg_s": 1e-6,
    "absolute_temperature_k": 1e-3
  },
  "composition_coupling": "predicted"
}
```

Un résultat `Solution` porte les trois normes de convergence, le nombre d’itérations et l’équation la plus éloignée de sa cible. Une norme non finie, négative ou supérieure à son seuil produit `NotConverged`. Une topologie ou une condition aux limites mal posée produit `IllPosed` avec les objets concernés. Les tests de ces contrats se trouvent dans [les essais de fondation](../../../back/crates/gazflow-core/tests/foundations.rs).

### Consigne locale de régulateur GasLib

Dans `Gas.xsd`, le type `controlValveType` permet un régulateur local avec `pressureSet` ou un régulateur commandé dans un intervalle de différentiels. L’import conserve la consigne locale dans `pressure_set_pa_abs`. Une valeur en barg emploie la référence atmosphérique de l’import. La présence simultanée d’une consigne locale et de bornes différentielles déclenche une erreur qui nomme le régulateur. [Schémas GasLib](https://gaslib.zib.de/format.html)
