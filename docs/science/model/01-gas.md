# Propriétés du gaz dans le noyau v2

## Composition et choix d'EOS

`Composition` contient les 21 fractions molaires GERG. Le constructeur exige des fractions
finies dans [0 ; 1] et une somme à 1 à `1e-12` près. La tolérance couvre les arrondis en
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
par leur total de 100,001 pour traiter l'arrondi du tableau. [Familles H et B selon NaTran](https://www.natrangroupe.com/nos-actions/continuite-dapprovisionnement/Projet-de-conversion-du-gaz-B-au-gaz-H)

`Gerg2008` est le choix de référence sur toute la gamme de composition. Le port Rust `aga8`
calcule le point homogène à pression et température données. Une erreur de densité sort avec
un statut explicite. L'adaptateur applique les limites de coordonnées de la plage étendue
(60 à 700 K, pression absolue positive jusqu'à 70 MPa). La plage normale publiée est 90 à
450 K jusqu'à 35 MPa. Le contrôle numérique de stabilité ne tient pas lieu de calcul
flash en présence de plusieurs phases. [Kunz et Wagner, 2012](https://doi.org/10.1021/je300655b)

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

La [grille V2 NIST](../validation/cases/gerg-nist-grid/README.md) couvre 294 états de 1 à
250 bar et 250 à 350 K. Elle compare dix valeurs et dérivées au C++ NIST à `1e-6` relatif.
Le [recoupement HEOS](../validation/cases/gerg-nist-grid/recoupement-heos.md) conserve les
écarts de modèle et les échecs de flash HEOS. La qualification de la grille concerne la
branche homogène calculée par GERG. [Adaptateur GERG](../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)

`IdealGas` utilise `Z = 1`, `ρ = p/(RₛT)` et une capacité thermique massique fournie par
l'appelant. `PseudoCritical` reproduit les corrélations Papay ou AGA linéaire du plan avec
`p_c`, `T_c`, `M` et une capacité idéale fournis. Leurs grandeurs thermiques sont calculées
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
dérivées de la table isotherme portent sur la pression. [Fornberg, 1988](https://doi.org/10.1090/S0025-5718-1988-0935077-0)

Avec deux ou trois sources, des polynômes de Bernstein exprimés sur le simplexe des
fractions interpolent les coefficients de spline. Les compositions aux nœuds sont les
mélanges réels des sources. La dérivation utilise les fractions des sources 1 et 2, la source
0 portant le solde. Une demande à plus de trois sources choisit l'évaluation directe avant
de résoudre. `GasTable::evaluation` donne la valeur `EosEvaluation` transmise à
`ModelStamp`. Les dérivées et Hessiens de `Z` et `ρ` calculent exactement les dérivées de
l'interpolant, y compris les termes mixtes. [Implémentation](../../../back/crates/gazflow-core/src/gas/table.rs)

Les contrôles sur des grilles fines indépendantes atteignent `1e-6` relatif sur `Z`. Pour le
simplexe CH₄-H₂-N₂, le degré 10 a échoué à 72,5 bar avec `1,96e-6` d'écart relatif. Le
degré 14, testé avec le même seuil, satisfait cette grille de référence. Une grille ou une
composition différente doit vérifier l'erreur sur son propre domaine. Les tests comparent
les dérivées renvoyées aux différences finies de la table et contrôlent les raccords.
[Test des trois régimes](../../../back/crates/gazflow-core/tests/gas_tables.rs)

## Coût d'évaluation

Le banc Criterion utilise Rust 1.88 dans Docker sur un Intel Core Ultra 7 155H (x86-64).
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
| Pression, source unique | 0,029 µs | 0,111 µs [0,109 ; 0,112] | 0,152 µs |
| Pression-température, source unique | 0,056 µs | 0,088 µs [0,086 ; 0,091] | 0,234 µs |
| Bernstein ternaire isotherme, fractions variables | 0,536 µs | 1,236 µs [1,178 ; 1,307] | 4,137 µs |
| Spline locale ternaire isotherme CH₄/H₂/N₂, fractions variables | 0,056 µs | 0,140 µs [0,137 ; 0,145] | 0,441 µs |

À 1, 5 et 21 constituants non nuls, l'appel direct complet coûte respectivement 1,585,
5,364 et 14,302 µs. Les durées sont les estimations centrales Criterion, avec l'intervalle de
confiance à 95 % pour la colonne visée par le budget. La cible de 0,2 µs est atteinte en
pression seule, en bicubique et par la spline locale sur le ternaire isotherme CH₄/H₂/N₂. Deux mesures indépendantes placent la bicubique à 0,096 et 0,088 µs après dérivation directe des poids tensoriels, contre 0,436 µs avec les duaux. Pour le simplexe de Bernstein, le temps avec dérivées passe de 15,445 à 1,236 µs, soit un gain d’un facteur 12,5. Ce régime reste 6,2 fois au-dessus du budget D14.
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
[0,127 ; 0,143] pour 64 × 64 cellules de composition et 120 cellules de pression
sur [1 ; 250] bar. À ce maillage, la construction coûte 0,705 à 0,824 s sur les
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

`GasTable::build_local_ternary_isothermal` et
`GasTableCache<Gerg2008>::get_or_build_local_ternary_isothermal` sélectionnent
explicitement la spline locale. Le cache construit la table à la demande et
la réutilise pour la même température exacte. La configuration fixe l’ordre
(CH₄, H₂, N₂), la plage d’ajustement de 1 à 250 bar absolus, 120 cellules de
pression et 64 cellules par axe de fraction. Chaque instance est isotherme
et accepte une température de construction entre 250 et 350 K inclus.
Le régime sérialisé par `ModelStamp` est `local_ternary_isothermal_table`.
`local_fraction_cells()` indique la résolution des axes de fraction.
Les constructions de tables existantes conservent leurs interpolants
de pression et de température et, pour les mélanges, de Bernstein.

Le même ajustement est appliqué aux huit grandeurs de `EosValues`. Les
fonctions `compressibility`, `compressibility_with_derivatives` et
`evaluate` partagent les mêmes coefficients pour Z. L’appel complet renvoie
également les dérivées analytiques de la spline de ρ. Le banc public inclut
la validation des entrées et l’indexation des cellules dans chacun des trois
temps. La construction hors mesure coûte 0,785 s à 288,15 K sur ce banc et
0,687 à 0,930 s dans la calibration à huit températures. Les huit champs
occupent 35 337 408 octets de coefficients résidents (33,70 Mio). La somme
maximale des grands buffers simultanés pendant l’ajustement est
69 619 968 octets (66,40 Mio), hors allocations auxiliaires.
Chaque température construite et conservée par le cache ajoute une table.

L’exemple `cargo run --release -p gazflow-core --example simplex_local_validation -- --api 250 262.381 277.419 288.15 300 315.173 337.641 350`
sonde l’API publique sur huit isothermes, à raison de 27 541 états chacune.
L’écart relatif maximal de Z contre GERG est de 8,406 × 10⁻⁷ à 262,381 K.
Les Hessiens concordent avec les différences finies de l’interpolant,
avec des directions unilatérales physiques aux faces et aux sommets.
L’exemple vérifie les raccords C² aux mailles intérieures et la tangente C¹
aux deux bornes de pression. Le test d’intégration recoupe les huit valeurs
aux nœuds GERG et vérifie aussi les termes mixtes du Hessien de ρ hors nœud.
La tolérance de 10⁻⁶ et le budget de 0,2 µs revendiqués ici portent sur Z
dans la configuration et le protocole ci-dessus. [API](../../../back/crates/gazflow-core/src/gas/table.rs) ·
[Banc public](../../../back/crates/gazflow-core/benches/gas_eos.rs) ·
[Test d’intégration](../../../back/crates/gazflow-core/tests/local_gas_table.rs)

## Transport et bases calorifiques

Pour le gaz naturel sans H₂, la viscosité suit Lee, Gonzalez et Eakin avec la masse volumique
calculée à l'état courant. Une fraction H₂ positive sélectionne le modèle dense à un fluide
Lennard–Jones avec les règles de Lorentz–Berthelot. Le seuil nul reflète l'absence de domaine
LGE démontré pour l'enrichissement. Une étude à composition variable choisit la corrélation
avant de résoudre, y compris à ses états limites. Les paramètres Lennard–Jones couvrent les
espèces du tableau 6 d'Owuna et al. (2025). Le modèle retourne une erreur pour les autres
espèces présentes dans le gaz.
[Lee, Gonzalez et Eakin, 1966](https://doi.org/10.2118/1340-PA)
[Galliéro et al., 2005](https://doi.org/10.1021/ie050154t)
[Paramètres et formulation dense, Owuna et al., 2025](https://doi.org/10.1021/acs.jced.5c00401)

La comparaison indépendante sur 15 mesures de méthane et de mélanges secs H₂/CH₄ obtient
au plus 4,04 % d'écart aux points retenus. Les incertitudes de mesure et les dispersions
des corrélations fixent le seuil de chaque comparaison. [Cas V2 viscosité](../validation/cases/viscosity-owuna/README.md)

Les propriétés calorifiques suivent l'ISO 6976:2016. La température de combustion et les
conditions du volume de comptage sont indépendantes. Les bases molaires et massiques sont
accessibles indépendamment du domaine des corrections de volume. Le calcul du débit
d'énergie conserve la référence de volume employée par le PCS ou le PCI. Les trois recettes
d'essai de l'annexe D utilisent les références du classeur ISO correspondant à chaque
couple de températures. [Calcul ISO 6976 et références NaTran](calorific-iso6976.md)
