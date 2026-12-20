# Quelle précision pour la pointe de demande de 10 % ?

Sur GasLib-135, trois plafonds de pas sur quatre respectent les critères
temporels aux heures communes. Le plafond de 3 600 s échoue sur le stock.
Le choix du maillage déplace aussi le niveau du stock, même lorsque chaque
simulation conserve bien la masse. Le scénario utilise 29 stations en
dérivation forcée. Aucune mesure de terrain ne sert de référence ici.

[Relevé et empreintes](raffinement.json) · [Étude initiale](README.md) · [Méthode TR-BDF2](../../../../model/07-numerics.md) · [Seuils B13](../README.md)

## Quatre plafonds avec le doublement de pas

Les soutirages augmentent linéairement de 10 % jusqu’à midi puis reviennent
à leur valeur de départ à minuit. On conserve les 3 533 cellules, la longueur
maximale de 2 km et les tolérances du [diagnostic à 15 s](README.md).
Ce minimum demandé remplace le réglage de 60 s du banc initial, où les
deux estimateurs s’arrêtaient à midi. Cette expérience laisse intactes
les valeurs par défaut du logiciel.

Les colonnes pression, débit et stock donnent les écarts absolus maximaux
face au pas fixe de 37,5 s aux 24 heures communes, sans interpolation.
La dernière colonne change seulement le pas de référence. Les maxima sont
pris sur 135 pressions, 170 débits signés et le stock total. Les durées
proviennent de passages uniques sur poste partagé, réalisés en plusieurs séries.

| Plafond (s) | Pas acceptés / rejetés | Simulation (s) | Pression (Pa) | Débit (kg/s) | Stock (kg) | Stock face à 75 s (kg) |
|---:|---:|---:|---:|---:|---:|---:|
| 300 | 314 / 12 | 21,923 | 0,242352 | 0,000033476 | 0,228408 | 0,178 |
| 900 | 133 / 11 | 10,681 | 0,783338 | 0,000079711 | 1,774454 | 1,724 |
| 1800 | 90 / 18 | 6,847 | 1,329165 | 0,000086522 | 8,491797 | 8,442 |
| 3600 | 81 / 20 | 6,346 | 2,230891 | 0,000142903 | 11,612808 | 11,585 |

Les critères sont de 100 Pa, 0,01 kg/s et 10 kg, avec un défaut de bilan
absolu à 24 h limité à 1 g. Les quatre bilans respectent cette limite.
À 1 800 s, l’écart de stock maximal survient à midi. À 3 600 s, il survient
à minuit et dépasse 10 kg face aux deux références. Aucune simulation
adaptative du tableau ne tient le budget de 2 s. Les quatre essais ne
déterminent pas un plafond optimal ni une règle valable pour d’autres charges.

## À quelles dates vérifier la convergence temporelle ?

Les références à pas imposés terminent sans rejet, avec un bilan final
inférieur à 1 g en valeur absolue. Pour chaque paire, on mesure le maximum
sur les 24 heures rondes, puis sur **576 instants espacés de 150 s**,
de 150 à 86 400 s. Les mêmes fichiers servent aux deux lectures. Le contrôle
plus dense et le calcul à 18,75 s ont été ajoutés après examen des premiers
résultats. Les critères de décision des calculs adaptatifs restent horaires.

| Dates | Pas comparés (s) | Pression (Pa) | Débit (kg/s) | Stock (kg) |
|---:|---:|---:|---:|---:|
| 24 | 150/75 | 0,310030 | 0,000058645 | 0,200605 |
| 24 | 75/37,5 | 0,077203 | 0,000013293 | 0,050150 |
| 24 | 37,5/18,75 | 0,019266 | 0,000032140 | 0,012526 |
| 24 | 150/37,5 | 0,387234 | 0,000058572 | 0,250755 |
| 576 | 150/75 | 0,533556 | 0,000762210 | 0,200605 |
| 576 | 75/37,5 | 0,229408 | 0,000452710 | 0,050150 |
| 576 | 37,5/18,75 | 0,181811 | 0,000259896 | 0,012526 |
| 576 | 150/37,5 | 0,642565 | 0,000845965 | 0,250755 |

![Écarts absolus maximaux de débit, aux heures rondes puis toutes les 150 s](../../../../../assets/raffinement-debit.svg)

Pour les pas de 75 et 37,5 s, le maximum d’écart de débit passe de
0,0133 à 0,4527 g/s quand la lecture est plus dense. Le second se
situe à 12 h 05 sur `pipe_55`. Le changement de pente à midi rend
les seuls relevés horaires peu informatifs sur cette phase.

Pour chaque grandeur, on note `D(h)` le maximum de l’écart entre
les séries à pas `h` et `h/2` aux mêmes dates. La colonne des pas
indique la première paire. La paire suivante divise les deux pas par
deux. L’ordre observé est `log₂[D(h) / D(h/2)]`.

| Dates | Première paire (s) | Pression | Débit | Stock |
|---:|---:|---:|---:|---:|
| 24 | 150/75 | 2,01 | 2,14 | 2,00 |
| 24 | 75/37,5 | 2,00 | −1,27 | 2,00 |
| 576 | 150/75 | 1,22 | 0,75 | 2,00 |
| 576 | 75/37,5 | 0,34 | 0,80 | 2,00 |

Le stock présente une réduction proche d’un facteur quatre. Aux heures
rondes, l’écart maximal de débit remonte de 0,0133 à 0,0321 g/s sur
le dernier raffinement. D’où l’ordre négatif du tableau. Sur les 576
dates, il diminue de 0,4527 à 0,2599 g/s. Les ordres de la pression et
du débit dépendent des dates retenues. Le point du
maximum peut aussi changer entre deux paires. Ces rapports ne prouvent
aucun ordre uniforme sur le réseau. Les écarts des références aux heures
communes restent dans le quart des seuils B13.

## Quel effet a la longueur maximale des mailles ?

Les longueurs maximales de 2 000, 1 000 et 500 m donnent respectivement
3 533, 7 008 et 13 942 cellules. Chaque conduite est découpée en un
nombre entier de mailles. Les rapports des longueurs réelles varient donc
selon la conduite. Chaque maillage a sa propre initialisation stationnaire.

Les trois premières grandeurs sont des maxima absolus aux heures communes.
Les trois dernières sont des différences signées de stock, premier maillage
moins second. La variation compare les changements de stock entre 1 h et 24 h.
Il manque le stock à 0 h dans ces exports.

| Pas (s) | Mailles max. (m) | Pression (Pa) | Débit (kg/s) | Stock (kg) | À 1 h (kg) | À 24 h (kg) | Variation (kg) |
|---:|---|---:|---:|---:|---:|---:|---:|
| 75 | 2 000 / 1 000 | 0,383912 | 0,000032704 | 17,523704 | −16,423 | −17,380 | −0,957 |
| 75 | 1 000 / 500 | 0,094444 | 0,000008288 | 4,483615 | −4,205 | −4,448 | −0,243 |
| 75 | 2 000 / 500 | 0,478357 | 0,000040992 | 22,007319 | −20,628 | −21,828 | −1,200 |
| 37,5 | 2 000 / 1 000 | 0,383916 | 0,000032704 | 17,523709 | −16,423 | −17,380 | −0,957 |

À 75 s, le maximum d’écart de stock diminue d’un facteur 3,91 entre
les deux raffinements successifs. Le décalage entre les maillages
extrêmes atteint déjà 20,63 kg à 1 h. La variation sur les 23 h suivantes
diffère de 1,20 kg. Aucun seuil d’acceptation
spatial n’a été fixé.

### Quelle part du décalage précède la simulation ?

Un contrôle supplémentaire reprend chaque initialisation stationnaire
et calcule le [stock du profil initial](../../../../../../back/crates/gazflow-core/src/transient/study.rs)
avant tout pas transitoire. La masse de chaque cellule utilise son volume
et la moyenne des densités à ses deux extrémités. Les valeurs à 24 h
viennent des calculs à 75 s. Les signes suivent la convention du tableau précédent.

| Mailles max. (m) | Écart à 0 h (kg) | Écart à 24 h (kg) | Écart de variation sur 24 h (kg) |
|---|---:|---:|---:|
| 2000/1000 | −16,407179 | −17,380477 | −0,973298 |
| 1000/500 | −4,200793 | −4,447610 | −0,246818 |
| 2000/500 | −20,607971 | −21,828087 | −1,220116 |

Le décalage de niveau existe dès l’initialisation. Il associe les effets
du profil stationnaire discret et de l’intégration du stock sur ce profil.
Ce contrôle ne sépare pas leurs contributions. Comparer les variations
sur la journée réduit l’effet du niveau de départ, tout en conservant
un écart résiduel.

Contrôle temporel supplémentaire à 1 000 m, aux mêmes 24 heures.

| Pas (s) | Pression (Pa) | Débit (kg/s) | Stock (kg) |
|---|---:|---:|---:|
| 75/37,5 | 0,077190 | 0,000014817 | 0,050147 |

## Reproduire le contrôle

1. Reprendre le [protocole des pointes](README.md#reproduire-les-essais)
   sur `f20088e` ou `ae9d35b`, dont les arbres `back` sont identiques.
   Conserver deux fils Rayon, le facteur `1.10`, les sorties à chaque pas
   et les arrêts horaires. Les mesures de raffinement utilisent ce moteur
   antérieur au [changement du contrôle de Courant](../../../benchmarks/d14-full-networks/courant.md).
2. Conserver les références 150 et 75 s du premier banc. Avec le lanceur
   à minimum demandé de 15 s, imposer 37,5 puis 18,75 s et essayer le
   doublement adaptatif avec les quatre plafonds du tableau. Les variables
   d’environnement utilisent le point décimal.
3. Préparer deux copies du lanceur à 15 s. Appliquer le [correctif de maille](maille.patch)
   à la première et le [correctif de l’état initial](initial.patch) à la seconde
   avec la commande `patch --fuzz=0` du protocole, puis recompiler chaque banc.
   Sur la première copie, imposer 75 s avec `GAZFLOW_D14_CELL_LENGTH` à
   `1000` puis à `500`, ensuite 37,5 s à `1000`. Sur la seconde copie,
   ajouter `GAZFLOW_D14_INITIAL_ONLY=1` et lancer les trois maillages
   `2000`, `1000` et `500`. La durée renvoyée par cette variante
   couvre l’initialisation seule et reste exclue des mesures de simulation.
4. Appeler le [lecteur](raffinement.py) sur chaque paire d’exports.
   Par exemple, `python3 -B raffinement.py ref75.json ref37_5.json --interval 150 --steps 75 37.5`.
   Omettre `--interval` pour les heures rondes et `--steps` en adaptatif.
   Comparer les compteurs, les bilans et les empreintes avec le relevé.
   Les [tests hors ligne](test_raffinement.py) recalculent les écarts
   à partir des deux valeurs au point du maximum archivé. Retrouver
   les maxima sur tout le réseau exige le rejeu complet.
