# Quand passer de la détente analytique au calcul numérique ?

## Question fixée avant le calcul

La [solution de référence](ideal.md) montre que l’erreur de bord au
démarrage peut ne dépendre que de la taille de la cellule rapportée à
la largeur de l’éventail. Avec un nombre fixe de traversées, le relais
a lieu de plus en plus tôt à mesure que le maillage s’affine, mais la
résolution relative de l’éventail à cet instant change peu.

Essai exploratoire distinct du protocole en azote. Le défaut historique
et un calcul préliminaire de 5 ms sur 512 cellules en gaz parfait avec
relais après 32 traversées sont connus. Aucun résultat de cette série
ne sert à modifier le protocole principal.

Comparer sur N = 256, 512, 1 024 et 2 048 cellules le départ immédiat, le
relais après 32 traversées et un relais après ⌈√N⌉ traversées de la première
cellule, à chaque fois au premier pas entier admissible. La première largeur
vaut L(1/(4N) + 3/(4N²)). Dans le dernier cas, la durée de l’amorce tend donc
vers zéro en N⁻¹ᐟ² tandis que le nombre de cellules résolues dans l’éventail
augmente. Les deux amorces coïncident à 1 024 cellules, ce qui donne un
contrôle d’identité.

Garder le gaz parfait à γ = 1,4, le repos à 5,13 MPa et 283,15 K,
la géométrie, le CFL de 0,45 et les 171 ms du banc sans frottement.
Comparer à la pression sonique p★ = p₀(5/6)⁷. Relever l’écart absolu
maximal sur les **seuls états acceptés après le relais**, au relais
inclus, au dernier état inclus, et sur les prédicteurs séparément.
Répéter la première comparaison à partir de 10 ms pour les trois variantes,
sans compter les états prescrits. Vérifier la décroissance stricte du
maximum au raffinement, l’évolution des erreurs tardives et le bilan de
chaque quantité conservée. Publier chaque variante même en cas d’absence
de décroissance. Aucun seuil d’acceptation physique n’est défini.

## Résultats

La durée est donnée en millisecondes et les erreurs en pascals. Une
ligne à zéro traversée décrit le démarrage immédiat. Les deux amorces
à 1 024 cellules donnent les mêmes valeurs, vérifiées avant publication
et affichées une seule fois.

<!-- chiffres:ideal -->
| Cellules | Traversées | Relais (ms) | Max. accepté (Pa) | Max. prédicteur (Pa) | Max. accepté dès 10 ms (Pa) |
|---:|---:|---:|---:|---:|---:|
| 256 | 0 | 0,000 | 42641,43 | 42847,44 | 712,50 |
| 256 | 32 | 5,713 | 411,62 | 414,89 | 385,04 |
| 256 | 16 | 2,877 | 1333,87 | 1337,09 | 604,90 |
| 512 | 0 | 0,000 | 42813,03 | 43009,85 | 273,49 |
| 512 | 32 | 2,840 | 365,95 | 367,37 | 186,41 |
| 512 | 23 | 2,046 | 680,20 | 685,55 | 172,61 |
| 1024 | 0 | 0,000 | 42897,37 | 43089,44 | 76,26 |
| 1024 | 32 | 1,416 | 343,94 | 345,47 | 72,42 |
| 2048 | 0 | 0,000 | 42939,29 | 43128,90 | 22,62 |
| 2048 | 32 | 0,707 | 335,74 | 338,33 | 29,13 |
| 2048 | 46 | 1,014 | 180,90 | 182,51 | 33,10 |
<!-- fin:ideal -->

Sans amorce, le maximum sur les états acceptés reste supérieur à 42 kPa.
À 32 traversées, il décroît sur ces quatre grilles, mais le gain au
dernier doublement se limite à 8 Pa environ. Avec la règle en racine
carrée, il passe de 1 334 à 181 Pa. Cette tendance sur quatre grilles
ne démontre pas une convergence asymptotique.

À partir de 10 ms, les trois maxima diminuent strictement avec le pas
d’espace. Sur la grille fine, le départ immédiat est le plus précis,
avec 22,62 Pa contre 29,13 et 33,10 Pa. Aucun calcul ne dépasse
1,3 × 10⁻¹³ en résidu relatif de bilan. Le [transfert en gaz réel](raffinement-heos.md)
ajoute la vérification des temps de passage.

## Reproduction

Dans l’[environnement du banc](README.md#périmètre-et-rejeu), comparer
le [rapport](raffinement-ideal.json) à une nouvelle exécution.

```sh
python3 -B raffinement_ideal.py > ideal-rejoue.json
cmp raffinement-ideal.json ideal-rejoue.json
```
