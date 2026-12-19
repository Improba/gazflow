# E03 et R18. Propriétés de l'hydrogène normal et du CO₂

## Décision et domaine

Le [module de calcul](../../../../../back/crates/gazflow-study/src/special_gas.rs)
évalue à la demande trois propriétés d'un corps pur homogène. Il fournit la
masse volumique en kg/m³, la capacité thermique massique à pression constante
en J/(kg·K) et la célérité en m/s. La pression est absolue et la température
est en kelvins. Chaque état accepté est calculé directement par GERG-2008.
Les tables prolongées hors grille et les modèles de secours sont exclus.

| Fluide pur | Température admise, K | Pression admise, MPa absolus | Observation de laboratoire retenue |
|---|---:|---:|---|
| H₂ normal | 250 à 400 | 0,1 à 21 | 151 masses volumiques |
| CO₂ gazeux | 260 à 350 | 0,1 à 1,1 | 74 célérités |

Les bornes inclusives encadrent les observations et les points de la grille
ci-dessous. Les écarts ne sont vérifiés qu'aux points échantillonnés. La
température et la pression d'un point intérieur ne prouvent pas à elles
seules une précision uniforme dans le rectangle.

Le contrôle est **optionnel et limité aux trois propriétés**. Les autres
chemins du solveur gardent leurs domaines propres. Le module refuse tout
mélange, y compris les traces et le couple CH₄/H₂ à 90 % molaires de H₂.
Les [mesures binaires C01](../../h2-binary-thermophysics/README.md)
atteignent environ 50 % molaires. Elles ne couvrent pas les états
intermédiaires jusqu'au corps pur. La [mémoire thermique C03](../../transient/c03/README.md)
utilise aussi l'enthalpie et le transfert aux solides. La comparaison de cp
seul ne valide ni ce couplage ni un cycle de compression. Aucune carte de
machine, compatibilité de matériau, viscosité, détente, régulation ou
dynamique réseau n'est qualifiée par cette recette. Les gaz humides, les
mélanges d'impuretés, les états denses de CO₂, les phases liquides ou solides
et les équilibres multiphasiques restent exclus.

## Résultats du 17 décembre 2026

Les six essais Rust et les quatre contrôles Python passent. Toutes les valeurs
restent dans le seuil de non-régression de 0,5 %. **Pour 14 des 151 mesures
de masse volumique de l'hydrogène, l'écart de calcul dépasse néanmoins
l'incertitude élargie publiée.** Les 74 célérités du CO₂ restent dans les
incertitudes publiées. Cette comparaison ne fournit pas d'incertitude modèle.

### Écarts aux observations

Le tableau donne les écarts relatifs en pourcentage. La ligne H₂ « ensemble »
regroupe les deux campagnes suivantes. Les répétitions ne constituent pas
autant d'états indépendants.

| Série | Mesures | Biais (%) | p95 absolu (%) | Maximum absolu (%) | Hors incertitude |
|---|---:|---:|---:|---:|---:|
| H₂, masse volumique, ensemble | 151 | -0,0069882 | 0,0457302 | 0,0577443 | 14 |
| H₂, masse volumique, 2026 | 101 | -0,0102659 | 0,0482577 | 0,0577443 | 11 |
| H₂, masse volumique, 2024 réétalonné | 50 | -0,0003674 | 0,0330642 | 0,0366267 | 3 |
| CO₂, célérité | 74 | -0,0076113 | 0,0157642 | 0,0170767 | 0 |

### Écarts à HEOS

Les 60 états de la grille sont couverts, soit 180 comparaisons. L'écart
maximal se situe sur la capacité thermique du CO₂ gazeux. La grille
n'apporte aucune mesure directe de capacité thermique. Les classes de phase
sont celles du calcul indépendant de CoolProp.

| Fluide | Classe HEOS | Propriété | États | Biais (%) | p95 absolu (%) | Maximum absolu (%) |
|---|---|---|---:|---:|---:|---:|
| H₂ | `supercritical_gas` | Masse volumique | 10 | 0,0043160 | 0,0103944 | 0,0103944 |
| H₂ | `supercritical_gas` | cp | 10 | -0,0040011 | 0,0212581 | 0,0212581 |
| H₂ | `supercritical_gas` | Célérité | 10 | -0,0020665 | 0,0094336 | 0,0094336 |
| H₂ | `supercritical` | Masse volumique | 20 | 0,0052672 | 0,0208554 | 0,0300882 |
| H₂ | `supercritical` | cp | 20 | 0,0561979 | 0,1419369 | 0,1774134 |
| H₂ | `supercritical` | Célérité | 20 | 0,0129118 | 0,0383493 | 0,0424252 |
| CO₂ | `gas` | Masse volumique | 18 | 0,0030924 | 0,0055682 | 0,0055682 |
| CO₂ | `gas` | cp | 18 | -0,0532923 | 0,2463189 | 0,2463189 |
| CO₂ | `gas` | Célérité | 18 | 0,0110109 | 0,0335436 | 0,0335436 |
| CO₂ | `supercritical_gas` | Masse volumique | 12 | -0,0010138 | 0,0031919 | 0,0031919 |
| CO₂ | `supercritical_gas` | cp | 12 | 0,0167733 | 0,0290909 | 0,0290909 |
| CO₂ | `supercritical_gas` | Célérité | 12 | 0,0045194 | 0,0072151 | 0,0072151 |

Les contrôles de gaz parfait passent pour les deux masses molaires. Les
18 refus attendus couvrent deux voisinages critiques, quatre risques de
phase, huit sorties du domaine et quatre compositions non couvertes.
Aucune extrapolation ne contribue aux tableaux.

## Garde de domaine

1. Vérifier la composition complète, égale à la composition pure prescrite.
   Une fraction égale à un et un constituant additionnel, même dans la
   tolérance de somme molaire du noyau, sont refusés.
2. Refuser le voisinage critique si les écarts relatifs à la température et
   à la pression critiques sont respectivement au plus 5 % et 10 %.
   Les repères arrondis sont 33,145 K et 1,2964 MPa pour H₂, 304,1282 K et
   7,3773 MPa pour CO₂. Ces marges sont des exclusions de prudence.
3. Signaler un risque de phase pour H₂ à T ≤ 33,145 K. Pour CO₂, le signaler
   au-dessous de 216,6 K, puis au-dessous de 260 K dès 0,5 MPa, et jusqu'à
   304,1282 K dès 2,4 MPa. Ces valeurs arrondies sont conservatrices au
   regard du point triple et de la pression de vapeur saturante calculée à
   260 K, vérifiée entre 2,4 et 2,5 MPa. La monotonie de la pression de
   saturation le long de la courbe liquide-vapeur du corps pur laisse toute
   la plage admise en dessous de la saturation à T sous-critique. Ce filtre
   peut refuser un gaz stable. Il ne localise pas une transition.
4. Refuser tout autre état hors du rectangle propre au fluide. Une erreur
   de l'équation d'état reste une erreur. La réussite numérique de GERG-2008
   ne remplace jamais le contrôle de domaine.

## Observations indépendantes

Acquisition et extraction le 17 décembre 2026. Aucune des sorties GazFlow
ne participe à la sélection des lignes ou à l'estimation des incertitudes.

- **H₂.** L. Soba et R. Span, *International Journal of Thermophysics* 47,
  207, 3 décembre 2026, [DOI 10.1007/s10765-026-03878-5](https://doi.org/10.1007/s10765-026-03878-5).
  [Original HTML PMC13830556](https://pmc.ncbi.nlm.nih.gov/articles/PMC13830556/),
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  [Adaptation en CSV](h2.csv) des quatre premières colonnes de la table 6,
  unités conservées, suppression de la colonne d'écart à Leachman. Les 101
  lignes de 2026 précèdent les 50 de 2024 corrigées par les auteurs après
  réétalonnage du plongeur. Les répétitions sont conservées. Il reste 150
  quadruplets distincts après arrondi publié. Le gaz 6.6 a une pureté
  molaire annoncée de 0,9999996. Le calcul l'assimile à H₂ normal pur.
  L'essai couvre 253,147 à 393,153 K, 4,9012 à 20,0112 MPa et 3,011 à
  16,602 kg/m³. Le calcul multiplie les MPa par 10⁶ et applique à chaque
  densité sa propre incertitude élargie relative (k = 2, de 0,031 à 0,101 %)
  divisée par 100.
- **CO₂.** Q. Liu, X. Feng, B. An et Y. Duan, *Journal of Chemical &
  Engineering Data* 59, 2788-2798, 2014,
  [DOI 10.1021/je500424b](https://doi.org/10.1021/je500424b).
  [Fiche ThermoML](https://trc.nist.gov/ThermoML/10.1021/je500424b.html)
  et [JSON NIST](https://trc.nist.gov/ThermoML/10.1021/je500424b.json),
  version 2.0, dateCit du 29 septembre 2020.
  [Extrait CSV](co2.csv) des 74 lignes du premier jeu, CO₂ pur à 99,995 %
  en masse, phase gaz et résonateur cylindrique. Le second jeu concerne
  le propène et est écarté. La température va de 260 à 332,75 K, la
  pression de 228,71 à 1 017,33 kPa et la célérité de 242,761 à 281,299 m/s.
  Les kPa sont multipliés par 1 000. Le fichier fournit l'incertitude
  combinée élargie à 95 % par ligne, de 0,049 à 0,057 m/s.
  La source de l'extraction est le National Institute of Standards and
  Technology (NIST), [archive ThermoML, DOI 10.18434/mds2-2422](https://doi.org/10.18434/mds2-2422),
  [présentation du corpus](https://doi.org/10.1002/jcc.26842),
  [conditions de réutilisation](https://www.nist.gov/open/license).
  La transformation du 17 décembre 2026 conserve quatre valeurs numériques
  par observation et remplace les métadonnées XML/JSON par les en-têtes
  d'unités. Le NIST n'a pas examiné cette transformation.

Les incertitudes publiées restent distinctes du seuil numérique. Les
contributions de pression, de température et de composition ne sont pas
ajoutées une deuxième fois. Les valeurs sous la pureté déclarée ne
constituent pas des données sur un mélange contrôlé.

## Référence par modèle distinct

Le [NIST Chemistry WebBook](https://webbook.nist.gov/chemistry/fluid/)
propose des propriétés tabulées. La référence reproductible retenue est un
calcul HEOS de CoolProp 8.1.0 sous licence MIT, à distinguer d'une mesure.
La [grille](grid.json) est obtenue par recherche libre de l'état à pression
et température données. La phase n'est jamais imposée. L'extraction vérifie
que la solution reproduit la pression à 0,01 Pa et la température à 10⁻⁸ K.
Elle refuse la perte d'une ligne, une phase liquide ou des valeurs non
finies. Chaque fluide a 30 états, chacun portant les trois propriétés.

| Fluide et équation | Températures en K | Pressions en MPa absolus |
|---|---|---|
| [Hydrogène normal](https://coolprop.org/fluid_properties/fluids/Hydrogen.html), [Leachman et al.](https://doi.org/10.1063/1.3160306) | 250, 275, 300, 350, 400 | 0,1 / 1 / 5 / 10 / 15 / 21 |
| [CO₂](https://coolprop.org/fluid_properties/fluids/CarbonDioxide.html), [Span et Wagner](https://doi.org/10.1063/1.555991) | 260, 275, 300, 320, 350 | 0,1 / 0,25 / 0,5 / 0,75 / 1 / 1,1 |

Les états H₂ au-dessus de la température et de la pression critiques
portent le classement supercritique de HEOS (20 états). Les dix autres
états H₂ portent la mention `supercritical_gas`. Pour le CO₂, les 18 états
sous la température critique sont gazeux. Les douze autres portent la
mention `supercritical_gas` à pression inférieure à la pression critique.
Les équations peuvent partager des données historiques d'ajustement.
L'accord entre elles ne mesure pas l'erreur par rapport au gaz réel.

## Critères et reproduction

Le [banc Rust](../../../../../back/crates/gazflow-study/tests/special_gas_e03.rs)
calcule le biais moyen signé, le percentile 95 au rang entier supérieur et
le maximum des écarts absolus relatifs par propriété, par fluide et par
classe de phase HEOS ou série de laboratoire.
Les journaux donnent des fractions. Le biais utilise
`(calcul − référence) / référence`. Le nombre de dépassements de
l'incertitude publiée est compté séparément pour les observations. Le seuil
de non-régression, fixé avant exécution à 0,005 par valeur, écarte les
écarts d'au moins un ordre de grandeur supérieur aux dispersions usuelles
de ces mesures acoustiques. Il tolère des écarts de modèle plus larges que
les seules incertitudes expérimentales. Il n'exprime aucune exigence de
précision industrielle. Le critère de 0,5 % n'efface aucun dépassement
d'incertitude. Une valeur de pression en kPa fournie à la place des Pa est
injectée dans une copie de la grille et doit être détectée.

Un contrôle analytique distinct impose 300 K, 500 000 Pa absolus et un gaz
parfait de cp constant. Avec les masses molaires GERG de 2,01588 et
44,0095 g/mol, les relations `p = ρRT` et
`c² = cp RT / (cp − R)` sont contrôlées dans les deux cas. Ces deux
états ne sont jamais comptés parmi les mesures.

Depuis la racine du dépôt avec l'environnement Docker préparé, la recette
rapide lit les extraits et la grille figés hors réseau.

```bash
docker compose run --rm --no-deps back python3 -B /app/docs/science/validation/special-gas/e03/test_sources.py
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test special_gas_e03 -- --nocapture
printf '%s\n' '{"components":[["carbon_dioxide",1]],"pressure_pa_abs":500000,"temperature_k":300}' |
  docker compose run --rm -T --no-deps back cargo run --quiet --locked -p gazflow-study --example special_gas
```

L'[exemple](../../../../../back/crates/gazflow-study/examples/special_gas.rs)
attend un seul état et refuse les champs inconnus. Pour réexaminer les
sources, lancer dans un répertoire temporaire avec Python 3.12 et CoolProp
8.1.0, après avoir défini `E03` comme chemin absolu du présent répertoire.

```bash
curl -fsSL https://pmc.ncbi.nlm.nih.gov/articles/PMC13830556/ -o h2.html
curl -fsSL https://trc.nist.gov/ThermoML/10.1021/je500424b.json -o co2.json
python3 -B "$E03/sources.py" extract h2.html co2.json
python3 -B "$E03/sources.py" grid > grille-recalculee.json
cmp grille-recalculee.json "$E03/grid.json"
```

La page HTML peut varier avec son habillage. Le script publie l'empreinte
de chaque original récupéré et vérifie l'égalité des deux extractions.
Ne pas remplacer les cibles après examen des résultats du moteur.

```text
ea366625eb9cfb98cffaa24221f5e0d0ffcc73b7cc164dc8687441f84abe45ae  h2.html
8a6f64845df966b3fd0e05d8a92e0de61f32945686bac6276c55457df2c10723  co2.json
fef9e600f66eaf19aae06d94bbeeccd37deac849681a3bf1f4b6ca99b3521742  h2.csv
4b8b6faa103e9ebb4bc5b2c91d6495a90d0ce07ad7ac4e0b5174927961022fb4  co2.csv
711cc2b02ca82b0e11cbd7c94322a1cf172fe8c153d8959175b9807606ec9c52  grid.json
```

La [reconstruction en unités SI](precision/README.md) rapproche les 151 densités H₂ et les 74 célérités CO₂ des résultats Rust ligne à ligne. Elle situe les 14 dépassements d’incertitude H₂ et examine leur sensibilité à l’arrondi des mesures publiées.
