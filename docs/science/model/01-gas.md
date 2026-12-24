# Propriétés du gaz dans le noyau v2

## Composition et choix d'EOS

`Composition` contient les 21 fractions molaires GERG. Le constructeur exige des fractions
finies entre 0 et 1 inclus et une somme égale à 1 à `1e-12` près. La tolérance couvre les arrondis en
arithmétique flottante. Les fractions fournies restent inchangées. La masse molaire est
`M = Σ xᵢ Mᵢ`, en kg/mol, avec les masses utilisées par le NIST pour GERG.
[Composition et masses](../../../back/crates/gazflow-core/src/gas/composition.rs)
[Source NIST](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp#L676-L696)

| Préréglage | Composition molaire | Source |
|---|---|---|
| `methane_pur` | CH₄ pur, gaz d'essai G20 | [EN 437:2021, tableau 2](https://preview.sist.si/sist-preview/71721/68e0f2380d46411aa7695c5c48b2e9f5/SIST-EN-437-2021.pdf#page=12) |
| `g25` | CH₄ 86 %, N₂ 14 %, gaz d'essai de la famille L | [EN 437:2021, tableau 2](https://preview.sist.si/sist-preview/71721/68e0f2380d46411aa7695c5c48b2e9f5/SIST-EN-437-2021.pdf#page=14) |
| `gaz_h` | NIST1, exemple de gaz riche en méthane, avec N₂, CO₂, éthane, propane, butanes, pentanes et hexane | [GERG TM15, tableau 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284) |
| `gaz_b` | GU1, exemple de gaz riche en azote, avec CH₄, CO₂, éthane, propane et butanes | [GERG TM15, tableau 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284) |
| `h2_10`, `h2_20`, `h2_50`, `h2_100` | 10 %, 20 %, 50 % ou 100 % H₂, solde CH₄ | Recettes d’essai L2 employées par le cas NIST |

NIST1 et GU1 illustrent leurs familles. Les compositions effectivement livrées dépendent du
point du réseau et de la période. Le préréglage NIST1 divise explicitement les parts publiées
par leur total de 100,001 pour traiter l'arrondi du tableau.

`Gerg2008` est le choix de référence sur toute la gamme de composition. Le port Rust `aga8`
calcule le point homogène à pression et température données. Une erreur de densité sort avec
un statut explicite. L'adaptateur applique les limites de coordonnées de la plage étendue
(60 à 700 K, pression absolue positive jusqu'à 70 MPa). La plage normale publiée est 90 à
450 K jusqu'à 35 MPa. `Gerg2008::range(p, T)` indique si un état relève de la plage normale,
où s'applique l'incertitude publiée de 0,1 % sur la masse volumique, ou seulement de la plage
étendue. Le contrôle numérique de stabilité ne tient pas lieu de calcul
flash en présence de plusieurs phases. [Kunz et Wagner, 2012](https://doi.org/10.1021/je300655b)

Quand la recherche côté vapeur échoue, `aga8` relance l'inversion depuis 3, 2,5 puis 2 fois la
masse volumique pseudo-critique et peut converger, sans le signaler, vers une racine liquide.
L'adaptateur refuse donc avec `EosError::LiquidLikeRoot` toute racine plus dense que le point
pseudo-critique (`D_c = 1/Σ xᵢ/D_c,i`) à une température inférieure à `T_c = Σ xᵢ T_c,i`
(règle de Kay, constantes critiques des corps purs de GERG). Le CO₂ à 280 K et 50 bar, ou un
gaz riche en C₂⁺ à 220 K et 50 bar, sont refusés. Les états denses supercritiques restent
acceptés : gaz H à 100 bar et −10 °C, ou à 150 bar et 220 K. Ce critère est une garde, pas un
calcul d'enveloppe de phases : au-dessus de `T_c` pseudo-critique, un état de la zone
rétrograde d'un gaz riche n'est pas détecté. [Tests de la garde](../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)

Les valeurs sont renvoyées dans les unités SI du modèle. La masse volumique `ρ` est en
kg/m³, les capacités et l'enthalpie en base massique, le coefficient de Joule-Thomson en
K/Pa et la vitesse du son en m/s. `Z` et l'exposant isentropique sont sans dimension. Pour la
densité molaire `D` et la masse molaire `M`, les dérivées analytiques à composition fixée
proviennent des dérivées de pression du NIST. Les expressions qui suivent supposent que toutes
les quantités ont déjà été converties en SI.

```text
ρ          = M D
ρ_p|T      = M / p_D|T
ρ_T|p      = -M p_T|D / p_D|T
Z_p|T      = Z (1/p - ρ_p|T / ρ)
Z_T|p      = -Z (1/T + ρ_T|p / ρ)
```

Le port `aga8` inverse la pression en coordonnées logarithmiques. Au retour de
l’inversion, `properties()` calcule la pression directe en kPa et la renvoie
sans modifier la pression demandée dans `model.p`. La soustraction dans le
domaine logarithmique perd de la précision sur de faibles écarts de pression.
L’adaptateur conserve donc le retour direct `P₀` et affine la masse volumique
avec la pente analytique disponible, sans évaluation thermodynamique supplémentaire.

```text
e = fma(−1000, P₀, p)    en Pa
Δρ = ρ_p|T e             en kg/m³
ρ = fma(D, M, Δρ)        avec D en mol/L et M en g/mol
```

Chaque opération `fma` arrondit une seule fois le produit et la somme.
Si `|Δρ| > √ε × (D M)`, avec ε l’epsilon du type binaire64, l’adaptateur
conserve le produit initial. Cela borne l’amplitude du raffinement près
d’une inversion mal conditionnée. Les autres propriétés et les pentes
de densité restent évaluées par GERG à la racine initiale. La formule
des pentes de `Z` utilise la densité publiée. Les contrôles de validité,
la sélection de la racine et les seuils de bilan restent inchangés.
Le [contrôle décimal local](../validation/cases/gerg-nist-grid/README.md#précision-de-linversion)
porte sur la précision numérique en gaz homogène. Il ne garantit pas
la monotonie entre deux pressions flottantes consécutives.

### Réutiliser une évaluation directe

Pendant l’[intégration transitoire](../../../back/crates/gazflow-study/src/transient.rs)
avec GERG direct, isotherme et sans transport de composition, chaque calcul
dispose d’un [cache de 4 096 états](../../../back/crates/gazflow-study/src/gerg_cache.rs).
Les 21 fractions molaires doivent être identiques bit à bit à celles du gaz
de l’étude. Toute autre composition appelle directement l’équation d’état.
La clé associe les bits de la pression absolue en Pa et de la température
en K. Deux pressions flottantes consécutives restent distinctes.

Un succès restitue toutes les propriétés et leurs dérivées. Une erreur
d’inversion n’entre jamais dans le cache. Quand le cache est plein, l’entrée
la plus ancienne par date d’insertion sort en premier. Deux calculs simultanés
peuvent résoudre le même état, mais ils ne l’insèrent qu’une fois. Le cache
disparaît à la fin de l’intégration. Le régime initial, les tables interpolées,
le couplage thermique et les mélanges transportés conservent leurs chemins
de calcul. Le mode publié reste `direct` puisque les états proviennent tous
de la même inversion sans interpolation. [Mesures sur le réseau 582](../validation/planning/cache42/README.md).

### Comparaison au NIST

La [grille V2 NIST](../validation/cases/gerg-nist-grid/README.md) couvre 294 états de 1 à
250 bar et 250 à 350 K. Elle compare dix valeurs et dérivées au C++ NIST à `1e-6` relatif.
Le [recoupement HEOS](../validation/cases/gerg-nist-grid/recoupement-heos.md) conserve les
écarts de modèle et les échecs de flash HEOS. La qualification de la grille concerne la
branche homogène calculée par GERG. [Adaptateur GERG](../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)

Le [contrôle de la célérité et de la détente](../validation/cases/gerg-nist-grid/README.md#célérité-et-détente-à-enthalpie-constante)
utilise les pentes de densité et les températures obtenues par inversion
à enthalpie fixée. Les 294 états satisfont les quatre contrôles internes.
Le [banc expérimental de détente sur H₂](../validation/h2-binary-thermophysics/detente-h2/README.md)
compare séparément le coefficient de Joule-Thomson de GERG aux mesures.

Le [banc CH₄/H₂](../validation/h2-binary-thermophysics/README.md) distingue
le recoupement entre implémentations de GERG et la comparaison aux mesures.
Les écarts de GERG dépassent l’incertitude publiée pour 62 des 391
masses volumiques et sept des neuf célérités adiabatiques.
La [vérification de H₂ normal et du CO₂ gazeux](../validation/special-gas/e03/README.md)
concerne des corps purs. Elle ne couvre pas les compositions intermédiaires
entre le dernier mélange mesuré, proche de 50 % molaires de H₂, et H₂ pur.

`IdealGas` utilise `Z = 1`, `ρ = p/(RₛT)`, `h = cₚT` et `cᵥ = cₚ − Rₛ`.
L’appelant fournit `cₚ`. La constante `Rₛ` vaut `R/M` à moins de la prescrire
pour le fluide de référence avec `with_specific_gas_constant`.
`PseudoCritical` prend en entrée `p_c`, `T_c`, `M` et une capacité idéale.
La masse molaire fournie détermine `Rₛ = R/M` indépendamment des fractions
passées à l’évaluation. `PseudoCriticalForm::max_pressure_pa` donne la pression maximale
annoncée pour le gaz naturel par Steinbach (2015, §10.1.1) : 70 bar pour AGA linéaire,
150 bar pour Papay. Ni l'évaluation ni le résultat ne la font respecter, et aucune borne de
température réduite n'est publiée. Ces corrélations ne sont pas qualifiées pour les gaz riches
en H₂ : pour H₂ pur à 70 bar et 283,15 K, Papay donne `Z = 1,000001` contre 1,0430 pour GERG. En posant `π = p/p_c` et `θ = T/T_c`, les deux corrélations s’écrivent

```text
Papay          Z = 1 − 3,52 π 10^(−0,9813 θ) + 0,274 π² 10^(−0,8157 θ)
AGA linéaire   Z = 1 + (0,257 − 0,533/θ) π
```

Le modèle pseudo-critique obtient la correction d’enthalpie
par intégration de `(∂h/∂p)ₜ = v - T (∂v/∂T)ₚ` à partir de la pression nulle. Ce choix
fournit une approximation calorique cohérente avec `Z(p,T)` pour les comparaisons de
littérature. [EOS et contrôles différentiels](../../../back/crates/gazflow-core/src/gas/eos/reduced.rs)
[Comparaisons GasLib, Steinbach](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-10.pdf#page=3)

## Tables et dérivées

Le cache construit des tables immuables pour une instance d'EOS et une spécification de
grille. En isotherme, l'interpolant est une spline cubique en pression. Avec thermique, il
est le produit tensoriel de splines cubiques en pression et température. Les pentes aux
extrémités suivent la formule de différentiation unilatérale à cinq points. Les raccords
intérieurs sont C². Hors plage, chaque axe prolonge sa tangente avec des raccords C¹. Les
dérivées de la table isotherme portent sur la pression. Une solution stationnaire ou transitoire
peut utiliser ce prolongement si les propriétés restent valides. Quand les pressions
sortent de la plage de la table, le résultat détaillé publie un avertissement nommé par nœud, et par conduite pour ses frontières et pressions
moyennes de maille, indiquant que la continuation tangente a été utilisée (la plage de la table
n'est alors plus garantie par son étalonnage). [Fornberg, 1988](https://doi.org/10.1090/S0025-5718-1988-0935077-0)

Dans le régime `CompositionTable` à deux ou trois sources, des polynômes de Bernstein exprimés sur le simplexe des
fractions interpolent les coefficients de spline. Les compositions aux nœuds sont les
mélanges réels des sources. La dérivation utilise les fractions des sources 1 et 2, la source
0 portant le solde dans le cas ternaire. Dans le cas binaire,
seule la fraction de la source 1 est indépendante. Une demande à plus de trois sources choisit l'évaluation directe avant
de résoudre. Si une composition locale ne se décompose pas sur les sources et que celles-ci sont affinement
dépendantes (deux sources confondues, ou une troisième source mélange des deux autres), le
refus le dit explicitement au lieu d'annoncer une composition hors du simplexe. `GasTable::evaluation` donne la valeur `EosEvaluation` transmise à
`ModelStamp`. Les dérivées et Hessiens de `Z` et `ρ` calculent exactement les dérivées de
l'interpolant, y compris les termes mixtes. [Implémentation](../../../back/crates/gazflow-core/src/gas/table.rs)

La table interpole séparément `ρ` et `Z`. Dans le [résidu de conduite](02-pipe.md),
le coefficient de quantité de mouvement vaut `χ = p_m/ρ(p_m)`. Le remplacer
par `Z(p_m) Rₛ T` introduirait l’écart entre ces deux interpolants. Pour
le stock, chaque demi-volume reçoit la densité à la pression de son port.
La [comparaison TransHyDE](../validation/transhyde/README.md) applique
GERG et Papay à ces états terminaux sur H₂ pur. Le [calcul du stock](../../../back/crates/gazflow-core/examples/transhyde_stock.rs)
distingue les températures fournies aux deux ports du cas uniforme à 283,15 K.

Les contrôles sur des grilles fines indépendantes atteignent `1e-6` relatif sur `Z`. Pour le
simplexe CH₄-H₂-N₂, le degré 10 a échoué à 72,5 bar avec `1,96e-6` d'écart relatif. Le
degré 14, testé avec le même seuil, satisfait cette grille de référence. Une grille ou une
composition différente doit vérifier l'erreur sur son propre domaine. Les tests comparent
les dérivées renvoyées aux différences finies de la table et contrôlent les raccords.
[Test des trois régimes](../../../back/crates/gazflow-core/tests/gas_tables.rs)

### Évaluation des conduites à température et composition fixes

Pour une table isotherme à une seule source, `IsothermalGas::with_table` valide la température,
les fractions et la composition, puis conserve une vue immuable des coefficients de pression.
En chaque point, le calcul de densité parcourt les quatre coefficients dans l'ordre de la
spline existante, y compris en prolongement tangent. Le contrôle de Courant et la jacobienne
des mailles demandent une dérivée première. Une seule interpolation fournit alors la densité
et sa pente en pression. La pente est ensuite appliquée aux dérivées des inconnues de la maille.
Les demandes de dérivées secondes conservent le calcul général.

Pour les diagnostics scalaires, les huit propriétés et leurs contrôles de validité sont conservés.
Les coefficients de Lee, Gonzalez et Eakin qui dépendent uniquement de la température et de la
masse molaire sont préparés avec cette vue. La viscosité reste évaluée à chaque densité. Une
viscosité prescrite garde la priorité et les compositions contenant de l'hydrogène conservent
la loi de Lennard-Jones ou la transition décrite plus bas. Aucune valeur calculée à une pression précédente n'est réemployée.

Les [tests de comparaison](../../../back/crates/gazflow-core/src/elements/pipe/prepared_tests.rs)
confrontent les deux chemins sur la grille du 135, entre ses nœuds, au-delà de ses bornes et
dans les deux sens de débit. Ils contrôlent aussi les refus, le changement de table, la borne
de Courant et les quatre dérivées des deux résidus de maille. L'effet sur une journée complète
se mesure séparément dans les [campagnes appariées D14](../validation/benchmarks/d14-full-networks/README.md).
Le [banc temporel B13](../validation/transient/b13/README.md) compare les
estimateurs et les pas de temps à maillage donné.

## Coût d'évaluation

Les chronométrages de cette section isolent les appels à l’EOS. Le banc Criterion utilise Rust 1.88 dans Docker sur un Intel Core Ultra 7 155H (x86-64).
GERG direct est mesuré à 70 bar absolus et 288,15 K. Les tables sont construites avant la
mesure. Les appels tabulés parcourent 64 points entre 2 et 238,25 bar, et entre 261,25 et 340 K
en thermique, avec des fractions de CH₄, H₂ et N₂ variables pour le simplexe.
L'appel complet restitue l'état et les dérivées premières et secondes de Z et ρ.

Le chemin isotherme à une source dérive seulement en pression. La bicubique combine
16 coefficients de spline par propriété. Les poids cubiques et leurs dérivées sont contractés selon les deux axes. Le test différentiel vérifie les six composantes avec un dual d’ordre 2, aux bornes, entre les nœuds et en prolongement.

Le noyau du simplexe conserve le polynôme de Bernstein ajusté. Les poids sont construits avec les puissances divisées par les factorielles, dont une partie se factorise par rangée. Les différences de coefficients donnent les dérivées analytiques aux degrés inférieurs. Pour le simplexe ternaire de degré 14, chaque contrôle de pression contracte 120 termes pour Z, deux fois 105 termes pour le gradient de composition, et trois fois 91 termes pour son Hessien. Les poids sont partagés entre les quatre contrôles de pression. La contraction porte ainsi sur 2 412 produits par point isotherme et par propriété hydraulique. Les contrôles sont regroupés par tuiles chevauchantes de sept valeurs pour quatre cellules. Le banc ternaire conserve environ 3,09 Mio de coefficients ainsi préparés, contre 0,90 Mio avant l’optimisation.

Les comparaisons avec le calcul Dual2 d’origine couvrent les deux et trois sources, l’intérieur, les faces, les sommets et les prolongements de pression et de température. Elles vérifient les dérivées mixtes et toutes les valeurs tabulées.

| Régime tabulé | Z seul | Z, gradient et Hessien | État complet, gradient et Hessien de Z et ρ |
|---|---:|---:|---:|
| Pression, source unique | 0,029 µs | 0,111 µs [0,109 à 0,112] | 0,152 µs |
| Pression-température, source unique | 0,056 µs | 0,088 µs [0,086 à 0,091] | 0,234 µs |
| Bernstein ternaire isotherme, fractions variables | 0,536 µs | 1,236 µs [1,178 à 1,307] | 4,137 µs |
| Spline locale ternaire isotherme CH₄/H₂/N₂, fractions variables | 0,049 µs | 0,130 µs [0,122 à 0,137] | 0,300 µs |
| Spline locale binaire isotherme gaz H/H₂, fractions variables | 0,031 µs | 0,058 µs [0,058 à 0,058] | 0,109 µs |
| Spline locale ternaire isotherme gaz H/H₂/gaz B, fractions variables | 0,054 µs | 0,123 µs [0,122 à 0,124] | 0,312 µs |

À 1, 5 et 21 constituants non nuls, l'appel direct complet coûte respectivement 1,585,
5,364 et 14,302 µs. Les durées sont les estimations centrales Criterion, avec l'intervalle de
confiance à 95 % pour la colonne visée par le budget. La cible de 0,2 µs est atteinte en
pression seule, en bicubique et pour chacune des trois configurations locales
mesurées. Les mesures locales utilisent un même cœur rapide à 288,15 K.
Deux mesures indépendantes placent la bicubique à 0,096 et 0,088 µs après
dérivation directe des poids tensoriels, contre 0,436 µs avec les duaux. Pour le simplexe de Bernstein, le temps avec dérivées passe de 15,445 à 1,236 µs, soit un gain d’un facteur 12,5. Ce régime reste 6,2 fois au-dessus du budget D14.
Une mesure séparée sur les mêmes 64 points estime la construction des bases à environ 0,61 µs et la contraction d’une propriété avec des bases préconstruites à environ 0,83 µs. Ces médianes de lots ne s’additionnent pas au temps Criterion. La contraction reste la phase la plus coûteuse dans cette mesure, suivie de la construction des bases. Le calcul à une seule source reste sur ses noyaux dédiés.
[Banc Criterion](../../../back/crates/gazflow-core/benches/gas_eos.rs)

## Prototype de spline locale pour un ternaire isotherme

Le prototype évalue Z sur 64 contrôles d’une spline cubique tensorielle en pression
et deux fractions indépendantes. Les nœuds GERG sont tous dans le triangle CH₄/H₂/N₂.
Les valeurs fantômes du rectangle proviennent d’une continuation quartique par
différences finies sur cinq nœuds physiques le long d’une corde. Les contrôles
partagés donnent des raccords C² entre cellules. Le prolongement en pression
utilise la tangente aux deux bornes (C¹).

Sur les mêmes 64 points variables à 288,15 K, avec la vérification des fractions,
l’indexation et le calcul du gradient et du Hessien, Criterion mesure **0,135 µs**
[0,127 à 0,143] pour 64 × 64 cellules de composition et 120 cellules de pression
de 1 à 250 bar. À ce maillage, la construction coûte 0,705 à 0,824 s sur les
quatre températures essayées, et utilise 259 545 appels GERG physiques. Les
coefficients de Z occupent 4 417 176 octets.

| Température (K) | Écart relatif maximal de Z contre GERG à 64 × 64 |
|---:|---:|
| 250 | 8,303 × 10⁻⁷ |
| 288,15 | 6,144 × 10⁻⁷ |
| 300 | 5,249 × 10⁻⁷ |
| 350 | 3,054 × 10⁻⁷ |

Chaque isotherme comporte 27 541 sondes, dont deux points par maille de composition,
les faces, les sommets et les côtés intérieurs des faces. Le maillage 48 × 48
dépasse 10⁻⁶ à 250 et 288,15 K sur les sondes intra-maille. À 64 × 64, les gradients
et Hessiens concordent avec les différences finies de l’interpolant, jusque sur
les faces et les sommets par des directions physiques. Les comparaisons mixtes
contre des différences de GERG, les raccords et le prolongement tangent sont
reproductibles par l’exemple. La borne d’erreur est observée sur ces sondes et ces
quatre isothermes. Ce prototype traite Z pour le ternaire indiqué.

Dans le conteneur Cargo, le banc `cargo bench -p gazflow-core --bench simplex_local`
et l’exemple `cargo run --release -p gazflow-core --example simplex_local_validation -- 250 32 48 64`
reproduisent le protocole. [Banc du prototype](../../../back/crates/gazflow-core/benches/simplex_local.rs) ·
[Exemple de calibration](../../../back/crates/gazflow-core/examples/simplex_local_validation.rs)

## Spline locale en production

La table locale GERG accepte deux ou trois recettes ordonnées à température
fixe. `GasTable::build_local_isothermal` construit directement la table et
`GasTableCache<Gerg2008>::get_or_build_local_isothermal` réutilise une table
quand les recettes, leur ordre et la température exacte correspondent.
Les raccourcis `build_local_ternary_isothermal` et
`get_or_build_local_ternary_isothermal` fixent les recettes (CH₄, H₂, N₂)
dans cet ordre. Chaque table couvre 120 cellules de pression de 1 à 250 bar
absolus et une isotherme de 250 à 350 K inclus. `local_fraction_cells()`
indique la résolution de 64 cellules par axe pour le ternaire de référence,
et de 96 cellules par axe pour les autres recettes locales.

`GasTableCache<Gerg2008>::for_gerg_study` sélectionne le régime avant le
calcul. Une source utilise une table en pression ou une bicubique si la
thermique est active. Deux ou trois sources utilisent par défaut la spline
locale en isotherme et le simplexe de Bernstein en thermique. À partir de
quatre sources, le choix par défaut est GERG direct. Le régime est transmis
à `ModelStamp` par l’appelant qui prépare l’étude. Ces choix par défaut
s’appliquent à ce sélecteur. Les études [stationnaire](../../../back/crates/gazflow-study/src/steady.rs)
et [transitoire](../../../back/crates/gazflow-study/src/transient.rs) de
`gazflow-study` demandent `EosEvaluation::Direct`. Un [préréglage](../../../back/crates/gazflow-study/src/config.rs)
y fixe GERG-2008 et 288,15 K.

Le sélecteur accepte aussi un régime demandé compatible, dont
GERG direct ou Bernstein pour deux ou trois sources. Une calibration locale
en échec remonte à l’appelant et ne crée aucune entrée de cache. Le choix
d’un régime différent se fait alors explicitement avant de résoudre.

Hors ternaire de référence, l’axe de composition utilise la coordonnée
`u = x + x(1 − x)(1 − 2x)`. La transformation symétrique conserve le
domaine triangulaire. Elle affine près des extrémités, avec une dérivée
strictement positive. Les dérivées sont ramenées aux fractions physiques
par la règle de chaîne, y compris les termes mixtes. Pour les recettes
ternaires générales, la continuation locale combine deux extrapolations
quartiques quand leurs cordes disposent de cinq nœuds physiques. Le poids
d’une corde croît avec la longueur disponible vers l’intérieur. Cette
pondération évite le changement brutal de direction au milieu d’une face.
Tous les appels GERG de construction et de validation restent dans le
simplexe des recettes physiques.

Avant de rendre une table locale, le constructeur vérifie que les huit
champs interpolés forment un état valide et compare Z à GERG sur des
points indépendants du maillage de construction. Les sondes couvrent chaque
cellule de pression à des compositions représentatives, chaque cellule de
composition à sept pressions, les faces et leur voisinage pour le ternaire.
`local_validation()` fournit le nombre de sondes et la plus grande erreur
relative de Z observée. Le seuil de rejet est 10⁻⁶ sur Z. Le diagnostic
indique la pression absolue et les fractions appliquées, ainsi que l’écart
ou le motif de l’échec. La calibration qualifie uniquement la recette et
l’isotherme sondés et ne borne pas l’erreur entre toutes les sondes.
Ce calcul homogène n’effectue aucun flash liquide-vapeur.

| Recettes ordonnées | Sondes par isotherme | Écart relatif maximal de Z, calibration | Grille indépendante |
|---|---:|---:|---:|
| Gaz H, H₂ | 1 944 | 4,75 × 10⁻⁷ | 5,40 × 10⁻⁸ |
| Gaz H, H₂, gaz B | 68 412 | 4,87 × 10⁻⁷ | 5,44 × 10⁻⁸ |

Les maxima portent sur les essais à 250, 288,15 et 350 K. Les gradients
en pression et composition et tous les termes du Hessien de l’interpolant
ont également été recoupés par différences finies. Le cas CO₂/H₂ à 250 K est refusé avec
un écart relatif de 1,014 × 10⁻⁶ à 10,3375 bar absolus au sommet CO₂ pur.
Il est également refusé à 288,15 K et passe les sondes à 350 K. Ces mesures
décrivent le résultat de la calibration du modèle homogène et ne déterminent
pas la phase du mélange.

La construction et la calibration prennent ensemble environ 0,16 à 0,17 s
pour gaz H/H₂ et 7,24 à 8,00 s pour gaz H/H₂/gaz B dans les essais ci-dessus.
Lors du banc épinglé à 288,15 K, la construction avec calibration prend
0,654 s pour CH₄/H₂/N₂, 0,091 s pour gaz H/H₂ et 4,204 s pour gaz H/H₂/gaz B.
La récupération d’un `Arc` en cache prend respectivement 28,45 ns,
20,62 ns et 34,40 ns dans ce banc. Les huit champs occupent 779 328 octets pour gaz H/H₂ et
77 153 472 octets pour gaz H/H₂/gaz B sous forme de
coefficients résidents. Les tableaux de travail principaux du ternaire général
occupent jusqu’à 152 748 288 octets simultanément pendant l’ajustement.
Le ternaire de référence garde 35 337 408 octets de coefficients.
Chaque cache conserve une table par jeu de recettes ordonnées et
température effectivement construits.

L’appel complet renvoie les huit grandeurs de `EosValues` et les dérivées
analytiques en pression et composition des mêmes splines de Z et de ρ.
Les fonctions `compressibility`, `compressibility_with_derivatives` et
`evaluate` partagent les mêmes coefficients pour Z. L’exemple
`cargo run --release -p gazflow-core --example local_source_validation`
reproduit les comparaisons pour les nouvelles recettes. L’exemple
`simplex_local_validation -- --api 250 262.381 277.419 288.15 300 315.173 337.641 350`
sonde le ternaire de référence sur 27 541 états par isotherme. Son pire
écart relatif de Z contre GERG est de 8,406 × 10⁻⁷ à 262,381 K.
[API](../../../back/crates/gazflow-core/src/gas/table.rs) ·
[Banc public](../../../back/crates/gazflow-core/benches/gas_eos.rs) ·
[Exemple des nouvelles recettes](../../../back/crates/gazflow-core/examples/local_source_validation.rs) ·
[Exemple du ternaire de référence](../../../back/crates/gazflow-core/examples/simplex_local_validation.rs)

## Tables thermiques locales à plusieurs sources

La voie thermique historique de Bernstein a été mesurée à nouveau avec
64 points faisant varier simultanément la pression, la température et
les fractions. Le binaire CH₄/H₂ prend 1,659 µs [1,567 à 1,736] pour Z,
son gradient et son Hessien. Le ternaire CH₄/H₂/N₂ prend 4,883 µs
[4,768 à 5,003]. La mesure précédente de 1,236 µs concernait le
simplexe ternaire isotherme.

| Régime thermique, 64 points variables | Z seul | Z, gradient et Hessien | État complet et dérivées de Z et ρ |
|---|---:|---:|---:|
| Bernstein binaire de degré 14 | 0,787 µs | 1,659 µs [1,567 à 1,736] | 3,817 µs |
| Bernstein ternaire de degré 14 | 1,035 µs | 4,883 µs [4,768 à 5,003] | 21,708 µs |
| Spline locale thermique binaire | 0,191 µs | 0,304 µs [0,280 à 0,333] | 0,820 µs |
| Spline locale thermique ternaire | 0,237 µs | 0,836 µs [0,817 à 0,860] | 2,858 µs |

Les deux captures publiques locales, épinglées sur un cœur rapide du
Core Ultra 7 155H, ont donné 0,151 puis 0,304 µs en binaire et
0,583 puis 0,836 µs en ternaire pour Z avec ses dérivées. Le binaire
a passé 0,2 µs au premier passage. La répétition ne confirme pas
cette cible et le ternaire la dépasse dans les deux cas. Le banc
public recalcule le stencil à chaque appel et les 64 points varient
sur tous les axes actifs.

Le banc de diagnostic ternaire du noyau retenu, avec la même empreinte
d’axes et des coefficients synthétiques, donne 1,123 µs en scalaire
et 0,368 µs en SIMD avec recalcul des stencils. Fournir les index et
les poids déjà calculés ramène le temps à 0,307 µs sur ce passage.
Ces mesures isolent la contraction. Elles ne servent pas à valider
la cible publique. Chaque stencil ternaire lit 256 coefficients f64
(2 Kio), effectue 328 accumulations vectorielles et termine par 15
produits scalaires en pression pour former le gradient et le Hessien.
La fusion expérimentale de l’indexation et des poids dans le
dispatch SIMD a été écartée après régression du temps public.
[Banc de diagnostic tensoriel](../../../back/crates/gazflow-core/benches/thermal_local.rs)

### Profilage et essais de disposition mémoire

Le profil gperftools du chemin public `compressibility_with_derivatives`
a enregistré 7 979 échantillons pendant la collecte Criterion, après
construction et échauffement de la table. Le noyau AVX concentre 62,1 %
des échantillons. La construction du stencil et de ses poids en
représente 19,9 %, dont 11,8 % pour `axis_stencil`. Le profil précédent
du microbanc préindexé comptait 93,2 % des 1 204 échantillons dans la
contraction AVX. Désassemblé, le corps de la contraction contient 32
sauts de contrôle de plages et 121 instructions qui accèdent à la pile
avec un registre YMM.

Trois prototypes ont conservé les coefficients de spline, l'ordre de
dérivation analytique et les contrôles du domaine. Les mesures ci-dessous
sont des estimations centrales, en µs, sur le Core Ultra 7 155H, avec
Docker et Rust 1.88 en release. Le banc public parcourt les mêmes 64 états
et exécute les trois appels réels. Chaque mesure comporte 24 échantillons
et 2 s de collecte, sur le CPU logique 20 sauf le prototype de bornes
sur le CPU 21. Les exécutions ont subi des variations de fréquence et
de charge. Le coût de calibration de la même table a varié de 46 à
92 s sur ces passages. La table de référence est inchangée.

| Variante | Z seul | Z, gradient et Hessien | État complet | Octets de coefficients |
|---|---:|---:|---:|---:|
| Référence, deux reprises | 0,460 / 0,553 | 0,874 / 0,898 | 3,931 / 4,644 | 658 791 936 |
| Contraction décomposée par plan de composition | 0,531 | 0,844 | 6,321 | 658 791 936 |
| Vérification des plages une fois par plan AVX | 0,443 | 0,794 | 5,854 | 658 791 936 |
| Panneaux pression et température pour Z | 0,286 | 0,634 | 3,651 | 723 733 824 |

Le découpage isole les accumulateurs du Hessien des boucles internes.
Le contrôle par plan vérifie la portée maximale d'un chargement de
quatre coefficients avant la contraction. Les comparaisons préindexées
de ces deux variantes recouvrent la dispersion des témoins, tandis que
l'appel à l'état complet est plus coûteux dans leurs captures publiques.
Le pavage regroupe les contrôles de pression et de température en
panneaux de huit cellules avec un halo de trois contrôles. Sur le même
exécutable et la même série synthétique, il donne 0,442 µs avec indexation
et 0,306 µs après indexation, pour 0,413 et 0,308 µs avec la disposition
actuelle. Les résultats synthétiques sont égaux bit à bit. Le pavage
ajoute 64 941 888 octets à la table réelle. Dans les quatre cas, la
calibration sur 170 650 sondes donne le même maximum relatif de Z,
8,303 × 10⁻⁷. Aucun prototype n'établit la cible de 0,2 µs ni un gain
reproductible justifiant son coût ou sa complexité. [Banc public](../../../back/crates/gazflow-core/benches/gas_eos.rs) ·
[Banc de contraction](../../../back/crates/gazflow-core/benches/thermal_local.rs)

`GasTable::build_local_thermal` et
`GasTableCache<Gerg2008>::get_or_build_local_thermal` demandent
explicitement la spline locale thermique et une grille de température.
La sélection pré-étude accepte les régimes sérialisés
`local_binary_thermal_table` et `local_ternary_thermal_table`.
L’identité du cache comprend les recettes ordonnées et l’axe exact
de température. Si l’ajustement échoue ou si GERG échoue à une sonde,
l’erreur identifie la pression, la température et les fractions. Les
régimes thermiques historiques conservent leurs interpolants.

La construction assemble des tranches isothermes entre 1 et 250 bar
absolus, puis ajuste les splines le long de la température. L’axe de
température demandé doit rester entre 250 et 350 K avec au plus 51
nœuds. Les contrôles de composition stockés suivent le simplexe avec
le halo de trois contrôles nécessaire aux stencils. GERG est évalué
uniquement dans le simplexe physique. Les splines ont des raccords C²
intérieurs et une continuation tangentielle C¹ aux bornes de pression
et de température. La contraction AVX2/FMA et son équivalent scalaire
évaluent le même interpolant. L’état complet renvoie les huit
grandeurs de `EosValues` et les dérivées des mêmes splines de Z et ρ.

Sur les coupes en T à pression et composition fixes, 21 nœuds cubiques
donnent des écarts allant jusqu’à 7,021 × 10⁻⁷ pour CH₄/H₂/N₂ et
1,084 × 10⁻⁶ pour gaz H/H₂/gaz B. Avec 31 nœuds, ces maxima sur les
mêmes coupes sont 1,196 × 10⁻⁷ et 1,475 × 10⁻⁷. Un ajustement
Chebyshev global à 9 nœuds donne jusqu’à 3,811 × 10⁻⁶ et
5,368 × 10⁻⁶ sur ces coupes. Avec 13 nœuds, ses écarts sont
7,638 × 10⁻⁸ et 1,525 × 10⁻⁷. La spline locale garde quatre contrôles
actifs en température et conserve les raccords entre cellules.
[Mesure isolée de l’erreur en température](../../../back/crates/gazflow-core/examples/thermal_accuracy_budget.rs)

La calibration à la construction teste le domaine de chaque table
et refuse tout écart relatif de Z supérieur ou égal à 10⁻⁶. À 31 nœuds
entre 250 et 350 K, elle donne 4,769 × 10⁻⁷ sur 11 460 sondes pour
CH₄/H₂ et 8,303 × 10⁻⁷ sur 170 650 sondes pour CH₄/H₂/N₂.
Le ternaire est aussi recoupé sur une grille GERG indépendante,
avec un maximum de 2,417 × 10⁻⁷. Le gradient, les termes mixtes,
les raccords C² et la continuation C¹ sont vérifiés séparément.
La borne est constatée pour les sondes, les recettes et les grilles
indiquées. [Exemple de validation hors maillage](../../../back/crates/gazflow-core/examples/verify_thermal_local.rs) ·
[Test d’intégration thermique](../../../back/crates/gazflow-core/tests/local_thermal_table.rs)

La mémoire des coefficients des huit champs vaut 25 717 824 octets
pour CH₄/H₂, et 658 791 936 octets pour CH₄/H₂/N₂. La borne
de construction est de 2 Gio de coefficients résidents par table.
Pour un ternaire à axe de composition raffiné, 31 nœuds de température
nécessitent 1 386 164 736 octets de coefficients. Les 51 nœuds dépassent
la borne mémoire pour ce cas et le constructeur les refuse. Au cours
de la construction, une tranche isotherme et ses intermédiaires
s’ajoutent aux coefficients déjà alloués. Le cache conserve une
instance par axe et par jeu de recettes effectivement construits.
La construction avec calibration a pris de 0,85 à 1,37 s pour le
binaire et de 39,40 à 48,65 s pour le ternaire lors des deux
mesures épinglées.
Le coût d’un appel à chaud et le coût de construction sont des
mesures distinctes. [Banc des appels publics](../../../back/crates/gazflow-core/benches/gas_eos.rs)

## Transport et bases calorifiques

Pour le gaz naturel sans H₂, la viscosité suit Lee, Gonzalez et Eakin avec la masse volumique
calculée à l'état courant. À partir de 1 % molaire d'H₂ (`HYDROGEN_TRANSITION_FRACTION`), elle
suit le modèle dense à un fluide Lennard–Jones avec les règles de Lorentz–Berthelot. Entre 0 et
1 %, `HydrogenTransition` pondère linéairement les deux lois :
`μ = (1 − w) μ_LGE + w μ_LJ`, avec `w = x_H₂ / 0,01` et LGE évaluée avec la masse molaire du
mélange. Les deux corrélations diffèrent de −6,2 % (méthane, 70 bar, 288,15 K), −7,5 %
(méthane, 1 bar) et −4,7 % (gaz analysé du test, 70 bar) ; sans cette transition, la
moindre trace d'H₂ créée par la diffusion numérique d'un front faisait sauter la viscosité
d'autant. La largeur de 1 % est une convention numérique, pas un paramètre ajusté. Les mélanges
de validation d'Owuna (10 % H₂ et plus) sont au-delà et leurs résultats sont inchangés.
Pour une composition variable,
[chaque gaz local](../../../back/crates/gazflow-core/src/transient/quality.rs)
utilise sa propre composition au moment où `IsothermalGas::new` le construit.
La [loi de transport](../../../back/crates/gazflow-core/src/gas/transport.rs)
peut donc varier d’une maille à l’autre.

Les paramètres Lennard–Jones couvrent les 21 espèces GERG :

| Espèces | Source des paramètres (ε/k, σ) |
|---|---|
| CH₄, N₂, CO₂, C₂H₆, C₃H₈, i/n-C₄, i/n-C₅, n-C₆, H₂, Ar | Owuna et al. (2025), tableau 6 |
| He, O₂, CO, H₂O, H₂S | Svehla (1962), NASA TR R-132, tableau I(a), ajustés sur la viscosité (He : méthodes 2 et 22 du rapport) |
| n-C₇ à n-C₁₀ | Relations de Chung et al. (1988), `ε/k = T_c/1,2593`, `σ = 0,809 V_c^(1/3)` (Å, cm³/mol), avec les constantes critiques de GERG-2008 |

Ces espèces ajoutées n'interviennent qu'en traces dans un gaz de réseau. Les paramètres de
l'eau, polaire, sont ceux d'un potentiel de Lennard–Jones ajusté à la viscosité de la vapeur.
Aucune mesure de mélange contenant ces espèces ne valide la loi.
[Lee, Gonzalez et Eakin, 1966](https://doi.org/10.2118/1340-PA)
[Galliéro et al., 2005](https://doi.org/10.1021/ie050154t)
[Paramètres et formulation dense, Owuna et al., 2025](https://doi.org/10.1021/acs.jced.5c00401)
[Svehla, 1962](https://ntrs.nasa.gov/citations/19630012982)
[Chung et al., 1988](https://doi.org/10.1021/ie00076a024)

La comparaison indépendante sur 15 mesures de méthane et de mélanges secs H₂/CH₄ obtient
au plus 4,04 % d'écart aux points retenus. Les incertitudes de mesure et les dispersions
des corrélations fixent le seuil de chaque comparaison. [Cas V2 viscosité](../validation/cases/viscosity-owuna/README.md)

Les propriétés calorifiques suivent l'ISO 6976:2016. La température de combustion et les
conditions du volume de comptage sont indépendantes. Les bases molaires et massiques sont
accessibles indépendamment du domaine des corrections de volume. Le calcul du débit
d'énergie conserve la référence de volume employée par le PCS ou le PCI. Les trois recettes
d'essai de l'annexe D utilisent les références du classeur ISO correspondant à chaque
couple de températures. [Calcul ISO 6976 et conditions de référence](calorific-iso6976.md)
