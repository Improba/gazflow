# Conduction multicouche dans le réseau transitoire

Le noyau Rust peut maintenant suivre, pour chaque maille hydraulique
d’une conduite choisie, un profil radial de paroi, revêtement et sol.
Les [géométries, capacités et résistances du modèle cylindrique](radial57.md)
restent celles du banc isolé. Le gaz est porté par les
[parcelles du réseau](05b-transient-thermal-coupling.md) qui se déplacent,
peuvent se mélanger aux nœuds et inverser leur sens. Les solides restent
attachés aux positions physiques de la conduite.

## Activation et reprise

Dans `ThermalInput.dynamic`, renseigner en Rust la table
`DynamicThermalInput.multilayer` par identifiant de conduite avec un
`thermal::multilayer::Input`. Le rayon intérieur doit être égal au
demi-diamètre hydraulique. Les conductivités, capacités, deux résistances
de contact, le coefficient de film, le maillage et la température au bord
extérieur sont explicites. Celle-ci vient de `pipe_ground_temperature_k`
ou de `ground_temperature_k`. Le solveur refuse un identifiant inconnu,
un profil incompatible ou deux modèles radiaux sur la même conduite.
Le coefficient global éventuel de cette conduite n’ajoute aucun échange
en parallèle. Les autres conduites conservent leur loi déclarée.

Cette option n’est pas ouverte dans le JSON d’étude. Une demande JSON
avec cette clé est refusée. Le modèle utilisé peut être sérialisé pour
la traçabilité. La reprise relit le `TransientState` avec la configuration
Rust fournie séparément. En l’absence de l’option, les nouveaux champs
vides sont omis et les anciens points de reprise restent lisibles.

Au départ permanent, le coefficient par surface interne vaut
$U=1/(\pi D\sum_i R_i)$, film compris. À l’initialisation du transitoire,
le profil de chaque maille est celui de la conduction stationnaire entre
son gaz et le bord externe. Cette initialisation s’applique également à
un départ hydraulique isotherme. Elle ne garantit pas un équilibre global
quand on change de modèle au départ.

Le point de reprise contient `quality.transport.multilayer_cells` par
conduite et par maille dans l’orientation enregistrée, en rayons croissants.
La reprise contrôle la topologie, l’inventaire hydraulique, les identifiants,
les nombres de mailles et les empreintes des données radiales dans chaque profil.
Une reprise incomplète échoue sans réinitialisation implicite.
La chronologie et les conditions extérieures relèvent du scénario fourni
par l’appelant. L’empreinte des matériaux seule ne les authentifie pas.

## Échange simultané

Chaque intervalle séparé par un front de parcelle a deux demi-intervalles
de sources, avant et après le transport. Le travail de pression est
appliqué à l’enthalpie de chaque parcelle selon le schéma existant. On
évalue alors sa température $T_p^*$ et sa capacité $C_p=m_p c_p$ à cette
pression. Cette capacité est gelée pendant la résolution thermique.

La longueur de maille est $L$. La fraction $f_{pj}$ de la maille $j$
occupée par la parcelle $p$ est mesurée sur la même coordonnée de masse
que pour le travail de pression. La résistance $R_0$ par mètre associe
le film et la première demi-cellule de paroi. Sur une durée $d$, le
transfert positif du gaz vers le centre de paroi $j,0$ est

$$
Q_{pj}=d\frac{L f_{pj}}{R_0}
(\widehat T_p-T_{j,0}^{+}),\qquad
C_p(\widehat T_p-T_p^*)=-\sum_j Q_{pj}.
$$

Chaque profil reçoit $\sum_p Q_{pj}$ côté gaz. Toutes les cellules
radiales suivent Euler implicite sur la même durée. La somme en masse
ne fait intervenir qu’une température de gaz par parcelle et qu’un
profil par maille, même quand les deux découpages se chevauchent.
Une parcelle enjambant deux mailles garde une seule enthalpie.

La [résolution](../../../back/crates/gazflow-core/src/thermal/multilayer/contacts.rs)
élimine d’abord les solides depuis le bord extérieur. Les deux découpages
ordonnés de la conduite forment un graphe sans cycle. À chaque intersection
suivante, il apparaît une nouvelle maille, une nouvelle parcelle ou les
deux. On élimine ces branches en ordre inverse puis on calcule chaque flux
en revenant dans l’ordre des contacts. Le coût est linéaire en nombre
de cellules solides et de contacts. Le gaz reçoit ensuite
$-\sum_j Q_{pj}/m_p$ dans son enthalpie massique, inversée avec l’équation
d’état. Avec $c_p$ variable, la température finale peut donc différer de
$\widehat T_p$.

Avec `thermal_relaxation`, les étages hydrauliques utilisent la première
température de paroi du début de pas et $1/(\pi D R_0)$. Ils ne font
pas progresser les profils acceptés. Le transport refait les échanges
avec le travail et les débits réalisés. Un essai rejeté ne modifie pas
l’origine. Quand le contrôle compare un pas entier et deux demi-pas, il
inclut chaque température de chaque couche avec le plancher thermique
existant.

## Bilans et domaine de preuve

Le résultat `thermal.balance.multilayer` donne en joules les stocks à
l’origine et à la fin, rapportés à 273,15 K, et les variations avant
arrondi des températures. Les trois tableaux suivent l’ordre paroi,
revêtement, sol. Les quatre flux intégrés sont orientés vers les rayons
croissants. Pour chaque matériau on vérifie séparément les variations
et les différences de stocks avec $\Delta E_i=Q_i-Q_{i+1}$. Le gaz porte
$-Q_0$ et le terme restant au bord externe du système est $-Q_3$.
Le résidu `coupled_internal_energy_residual_j` additionne les défauts du
gaz et de tous les modèles de solides actifs. Les bilans contigus
gardent le premier stock et le dernier, en cumulant les transferts.

Les [essais Rust](../../../back/crates/gazflow-core/tests/transient_multilayer.rs)
distinguent les vérifications suivantes.

- Un mode antisymétrique à trois parcelles sur deux mailles a une
  solution discrète analytique. Les gaz opposés laissent les solides
  immobiles. Un état uniforme vérifie le repos. Le mode symétrique est
  comparé au module isolé avec une capacité finie, qui partage les
  équations de conduction.
- Une conduite fermée de 100 m à 3 MPa contient initialement un gaz
  parfait à 310 K. Le champ lointain est à 286 K. Une cellule par
  matériau permet une intégration RK4 séparée des quatre capacités,
  avec $m c_v$ pour le gaz à volume constant et $p/T$ invariant.
  Ce témoin mesure l’erreur temporelle du couplage à maillage fixé.
  Les pas Euler de 120, 60 et 30 s couvrent une heure. Le pas de la
  référence vaut 0,25 s. À chaque division du pas par deux, le test
  exige une réduction supérieure à 20 % des écarts maximaux de pression
  et des quatre températures. Au pas le plus fin les plafonds sont
  2 kPa et 0,2 K pour la pression et la température du gaz.
- Une inversion avec injection d’un mélange à 50 % molaire d’hydrogène
  vérifie le travail de pression, les bilans par constituant et la reprise JSON à l’identique.
  Un autre essai vérifie l’enchaînement des stocks aux pas adaptatifs
  TR-BDF2. Le réseau à trois conduites vérifie le bilan externe avec
  un coefficient global, le modèle à deux capacités et le multicouche
  utilisés simultanément. Ces contrôles sont internes au logiciel.
- Le [témoin C02/C03/C04](../validation/transient/c04-delivery/README.md#compresseur-actif-inversion-et-détente)
  est rejoué en multicouche avec deux cellules de paroi, deux de revêtement
  et seize de sol. Il associe une commande de compression électrique,
  une détente, des injections à teneur variable en hydrogène et une
  inversion du débit. La référence indépendante des constituants livrés
  utilise comme entrées les débits de port du calcul. Elle ne constitue
  donc pas une référence de pression ou de débit.

## Mesures numériques du 27 décembre 2026

Les écarts maximaux à la référence RK4 de la conduite fermée sont pris
aux fins de pas, sur la première heure. La capacité du gaz à pression
constante est de 2 200 J/(kg K) et sa constante spécifique de 500 J/(kg K).
La géométrie et les propriétés sont celles de la
[coupe de référence](../validation/transient/radial57/protocole.md).

| Pas | Pression (Pa) | Gaz (K) | Paroi (K) | Revêtement (K) | Sol (K) | Défaut combiné maximal par pas (J) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 120 s | 944,43 | 0,10814 | 0,009737 | 0,010091 | 0,00006384 | 0,00006277 |
| 60 s | 508,79 | 0,05552 | 0,004937 | 0,005123 | 0,00003199 | 0,00006543 |
| 30 s | 264,65 | 0,02812 | 0,002485 | 0,002580 | 0,00001601 | 0,00007609 |

Les cinq écarts diminuent au raffinement. Le défaut de conservation,
calculé avec les stocks arrondis, reste sous 0,001 J par pas sans
décroissance monotone. Une cellule par matériau suffit pour vérifier
ce couplage temporel contre les mêmes capacités. Sur l’échelon de la
coupe isolée, cette grille donne jusqu’à 23,56 % d’écart normalisé avec
la référence continue. Elle ne résout donc pas les profils de diffusion.

Sur le [réseau avec compresseur](../../../back/crates/gazflow-core/tests/transient_delivery_coupled.rs),
la paroi de 12 mm reçoit un revêtement de 4 mm avec les propriétés et
contacts du banc isolé. Le rayon externe du sol vaut 0,9 m. Sur
24 pas de 2 s, le plus grand écart sur les quantités de constituants
livrées vaut 1,364 × 10⁻¹² mol et le défaut gaz et solides atteint au
plus 2,942 × 10⁻⁶ J par pas. Au changement de régime, le travail de
pression vaut −374 573,15 J et le débit à l’entrée de la conduite
−2,472 kg/s. Les douze pas après reprise sont identiques au calcul
continu. Le moteur étant électrique, ce témoin n’éprouve aucun soutirage
de gaz combustible.

## Limite observée au démarrage adaptatif

Sur la conduite fermée, TR-BDF2 avance 20 s par pas adaptatifs et garde
des bilans contigus. Le test part du même gaz à 310 K et du même bord
à 286 K que le cas de convergence, avec 2, 2 et 16 cellules radiales.
Il contrôle les états des solides transmis d’un pas accepté au suivant.

Un autre départ isotherme de la conduite de 100 m, avec pression amont
imposée et soutirage de 0,1 kg/s, active les échanges dès le premier
pas. Le même contrôle adaptatif refuse de démarrer.

| Maille axiale | Cause du refus observé à 0 s |
| ---: | --- |
| 100 m | Un étage reçoit 0,111639456 s alors que la CFL inverse exige plus de 0,111639968 s. |
| 10 m | L’erreur locale normalisée vaut 41,869625 au minimum d’étude de 0,1 s. La valeur maximale admise est 1. |

Le test `adaptive_flow_startup_respects_the_floor_or_earns_every_step`
conserve ces deux tentatives. Il exige un refus explicite au plancher
ou, si le solveur parvient à avancer, des estimations acceptables et des
bilans vérifiés sur tout le trajet. Le passage du test ne valide aucune
trajectoire en écoulement dans les deux cas de refus. Le raffinement
axial seul ne résout pas cette mise en régime.

## Limites

La discrétisation implicite des solides est d’ordre un en temps.
Le film reste constant. Les hypothèses de sol sec homogène, sans
transport d’eau, stratification ni conduction axiale, s’appliquent.
La conservation ne mesure pas l’erreur de phase d’un front thermique.
La [comparaison de Leeds](../validation/transient/radial57/leeds.md)
porte sur l’eau en laboratoire. Aucun de ces essais ne qualifie
expérimentalement la thermique d’un réseau gazier enterré.

## Reproduction

Depuis la racine du dépôt, exécuter les essais de la coupe seule, du
couplage, du modèle à deux capacités et du scénario de livraison.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test radial_multilayer --test transient_multilayer \
  --test transient_dynamic_thermal --test transient_delivery_coupled -- --nocapture
```
