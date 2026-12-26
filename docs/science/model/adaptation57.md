# Raffinement des conduites et du pas de temps

Le module Rust [transient::adaptation](../../../back/crates/gazflow-core/src/transient/adaptation.rs) permet de rejouer une étude depuis son permanent initial. Il s’utilise directement avec `RefinementStudy::run`. Le service d’étude conserve son choix de maillage et ses options historiques. Le [banc S5](../../../back/crates/gazflow-core/tests/transient_adaptation57.rs) fournit un exemple complet avec gaz parfait et calendrier imposé.

## Règle de décision

La première grille découpe chaque conduite suivant `max_cell_length_m`, avec une maille par conduite si la longueur maximale est absente. La topologie physique et les identifiants restent inchangés. Chaque grille conserve des cellules de même longueur à l’intérieur d’une conduite. La résolution peut varier d’une conduite à l’autre.

Pour chaque conduite, le calcul relève quatre maxima sur l’état initial et sur les extrémités de tous les pas acceptés.

- La différence absolue de pression entre les deux extrémités d’une maille mesure la variation spatiale.
- Les différences absolues de pression et de débit au même point entre deux dates successives mesurent les variations temporelles.
- Le plus grand saut de fraction molaire entre lots adjacents, tous constituants confondus, signale un front matériel.

Chaque différence est divisée par l’échelle positive fournie dans `RefinementPolicy` pour la grandeur correspondante, en Pa, kg/s ou fraction molaire. Le score est le maximum de ces rapports. Une variation de pression imposée, de débit demandé ou de commande hydraulique porte au moins à un le score des conduites adjacentes. Le contrôle considère aussi les limites à gauche, les actions conditionnelles déclenchées dans l’horizon et les intervalles de changement de régime des stations.

Un score au moins égal à un désigne une conduite à raffiner. Le nombre de mailles double par score décroissant, puis par identifiant à égalité, dans la limite de `max_cells` sur tout le réseau. Une conduite dont le modèle de quantité de mouvement est déjà quasi stationnaire conserve son unique maille. Quand seules ces conduites sont désignées, le calcul peut encore réduire le pas. Un front persistant et une perte de charge permanente peuvent continuer à désigner une conduite à chaque grille. Les indicateurs ne donnent donc aucune borne d’erreur.

## Faisabilité et preuves conservées

Après chaque sélection, le plafond de pas est divisé par deux. La campagne résout de nouveau le permanent avec le même réseau et les mêmes lois. Un saut à 0 s impose le permanent de gauche et la commande de droite au premier pas. Une divergence entre le frottement dynamique configuré et celui du modèle est refusée. L’empreinte des frontières inclut la grille, le calendrier, les paramètres du gaz et les fermetures hydrauliques. La campagne reconstruit les pressions, masses et éventuels historiques de lots ou de température depuis cette solution. Elle ne transpose aucune grandeur entre deux grilles. Deux permanents discrétisés peuvent avoir des stocks initiaux différents. Le contrôle de bilan s’applique séparément à chaque trajectoire. Les états de reprise externes et la réutilisation d’un préfixe de simulation sont exclus.

Le calcul utilise le [plancher inverse de Courant du solveur](07-numerics.md) sur le nouvel état initial. Sa valeur pour un pas ordinaire vaut le plus grand `Δx/(2 Λ)` des mailles inertielles, divisé par la fraction implicite de l’étage. Cette fraction vaut 1 pour Euler, environ 0,293 pour TR-BDF2, et la moitié en mode adaptatif. Le diagnostic préliminaire cherche sur chaque intervalle imposé de durée D une répartition en `ceil(D / plafond)` pas égaux. Chaque pas doit dépasser strictement le plancher et atteindre le minimum configuré. Le premier intervalle refusé, la maille limitante et la grille candidate figurent dans `TimeFloor`.

Cette projection fige les propriétés au départ et suppose la méthode ordinaire. Elle peut être prudente lors d’un redémarrage Euler. Elle ne garantit ni la faisabilité aux états suivants ni le respect de la tolérance de précision. Le contrôleur vérifie ensuite les étages réels, la croissance des pas et les événements. Les changements de commande et de recette ainsi que l’échéance doivent être atteints exactement. Les dates de sortie demandées doivent déjà appartenir à ce calendrier.

La campagne sérialisable conserve les grilles, leurs états initiaux, tous les pas acceptés des essais complets et le motif d’arrêt. Les budgets bornent les mailles par grille, les pas acceptés par essai et le nombre total d’essais, départ compris. Les motifs de refus ou d’épuisement du budget ne valent pas convergence. La comparaison de deux essais successifs donne, aux dates acceptées exactement communes après le départ, les écarts maximaux de pression aux nœuds, de débit aux deux ports de chaque conduite et de stock total. Les intervalles d’événements non résolus restent attachés à chaque série. Aucune interpolation ne rapproche les séries.

## Recette reproductible

Depuis la racine du dépôt, le [lanceur Docker](../../testing/cpu-budget.md) applique le quota CPU de la campagne.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation -p gazflow-core --test transient_adaptation57 -- --test-threads=1 --nocapture
```

Deux conduites horizontales de 4 000 et 500 m partagent une source à 3 MPa absolus. Le diamètre vaut 0,8 m. Le gaz parfait isotherme est à 300 K avec R = 500 J/(kg K). Le calcul Euler implicite néglige frottement et convection. La branche courte reste au repos. Sur la plus longue, la demande passe de 0 à 2 kg/s en 8 s, puis reste constante jusqu’à 24 s.

La grille témoin uniforme de 125 m utilise un pas de 0,25 s. Les écarts absolus sont maximisés aux douze dates de 2 à 24 s par pas de 2 s. Cette comparaison numérique utilise les mêmes équations et le même solveur.

Une seconde preuve utilise les caractéristiques des équations linéaires. À la source de pression imposée, la réflexion double la variation de débit de la première onde incidente. Avant le retour suivant, à trois temps de parcours, le débit d’entrée vaut donc `2 q_d(t − L/c)`, avec demande nulle avant le départ et `c = √(RT)`. Le débit atteint 2 kg/s à `L/c + 4 s`. La montée de 10 à 90 % dure 6,4 s, le plateau vaut 4 kg/s. Pour ce signal continu seul, le test interpole linéairement les premiers franchissements entre pas acceptés. Le dépassement est mesuré sur les échantillons, sans extrapolation.

### Résultats de la rampe

Sur les douze dates communes, les écarts au témoin uniforme diminuent sur les trois grandeurs.

| Grille (mailles de la conduite sollicitée + branche au repos) | Plafond de pas | Pression de sortie | Débit d’entrée | Stock total |
|---|---:|---:|---:|---:|
| Départ, 4 + 1 | 2 s | 553,25 Pa | 0,5404 kg/s | 3,868 kg |
| Recalcul local, 8 + 1 | 1 s | 325,90 Pa | 0,3033 kg/s | 1,892 kg |
| Écart entre ces deux grilles | | 227,35 Pa | 0,3165 kg/s | 1,976 kg |

La comparaison analytique ci-dessous mesure le maximum aux dates de chaque série. Un écart négatif sur la date à 50 % indique une avance. Le dépassement du plateau est nul aux points observés sur les quatre grilles.

| Mailles sollicitées | Pas | Écart maximal de débit d’entrée | Écart de date à 50 % | Durée de montée 10 à 90 % |
|---:|---:|---:|---:|---:|
| 4 | 2 s | 0,781050 kg/s | −0,430198 s | 90 % non atteint |
| 8 | 2 s | 0,795407 kg/s | −0,281377 s | 90 % non atteint |
| 8 | 1 s | 0,543981 kg/s | −0,166962 s | 10,216 s |
| 32 | 0,25 s | 0,299167 kg/s | −0,006919 s | 7,401 s |

À pas de 2 s inchangé, le doublement des mailles augmente légèrement l’écart maximal de débit. À 8 mailles, passer à 1 s réduit cet écart et permet de relever le franchissement à 90 %. La montée reste plus longue que les 6,4 s de la solution analytique, même sur le témoin uniforme. Le recul de l’erreur de phase ne suffit donc pas à établir la précision du front.

### Contre-épreuves et limites

Le banc couvre aussi le maintien du saut initial de 0 à 2 kg/s, le refus des modèles incohérents, l’absence de marquage au repos, les budgets de mailles et de pas, le refus d’une reprise incompatible, une branche statique qui bloque le pas plus court et le maintien de la loi quasi stationnaire sur une conduite de 80 m. La recette de qualité, avec frottement et constante du gaz dépendante du mélange, passe de méthane pur à 5 % molaires de dihydrogène à 8 s. Elle vérifie la détection du front et les résidus de masse et de quantité de matière de chaque constituant à tous les pas des deux grilles.

Ces cas construits ne couvrent ni un transfert conservatif entre grilles en cours de calcul, ni une validation thermique ou sur réseau instrumenté.
