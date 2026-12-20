# Le démarrage de durée variable se transpose-t-il à l’azote ?

## Protocole complémentaire

Les résultats du [protocole à 32 traversées](protocole.md) et de
[l’essai en gaz parfait](raffinement-ideal.md) sont connus. Ce contrôle
est exploratoire. Avant le calcul, conserver la même loi ⌈√N⌉, les quatre
maillages de l’essai parfait, le tableau HEOS 64 × 128 de l’azote et le
banc à 5,13 MPa sans frottement sur 171 ms. Le cas à 1 024 reprend le
relais de l’expérience précédente, les trois autres diffèrent.

1. Comparer les erreurs absolues maximales de pression de sortie sur les
   états acceptés à partir du relais inclus, puis à partir de 10 ms pour
   tous les essais. Comparer aussi les maxima sur les prédicteurs seuls.
   Mesurer la décroissance au raffinement et les écarts aux deux autres
   options. Sur les trois grilles déjà disponibles, contrôler les minima
   publiés sur les étages et la pression finale à 0,01 Pa près.
2. Sur les onze sondes PT206 à PT216 et les cinq baisses de 2 à 20 bar,
   comparer à la solution par similitude sans paroi. Garder les instants
   postérieurs au plus tardif des deux relais et communs aux trois
   calculs et à la référence. Vérifier les effectifs et les changements
   de censure. Évaluer les erreurs absolues moyennes et maximales,
   niveau par niveau. Refuser un choix par défaut si une seule moyenne
   augmente sur la grille la plus fine face au départ immédiat.
3. Vérifier la fermeture des trois bilans à 10⁻¹⁰ en relatif et garder
   les erreurs à l’intégrale exacte. Les erreurs numériques concernent
   une onde sans perte dans un gaz réel. Les données de capteur
   ne fournissent ici que les abscisses et le choix des niveaux.

## Incident du premier lancement

Le premier calcul s’est arrêté avant le premier pas. Sur la grille à
256 cellules, PT216 est situé à 61,465 m, au-delà du dernier centre
de cellule. L’interpolation est donc impossible. Le rejeu exclut
explicitement cette seule position à cette seule résolution, sans
extrapolation. À 171 ms, la tête de la détente de référence n’a pas
encore atteint cette sonde. Les trois autres maillages conservent les
onze sondes. La règle sur le maillage le plus fin reste identique.

## Résultats et décision

**La nouvelle règle réduit l’erreur de démarrage, mais elle échoue au
critère sur les temps de passage.** Sur la grille fine, après une baisse
de 2 bar, l’erreur absolue moyenne sur les dix sondes comparables passe de
21,33 à 34,95 µs. La variante reste un témoin de recherche. Le moteur de
réseau conserve le refus des ruptures.

![Comparaison des trois démarrages. L’erreur de pression diminue sur l’ensemble de la simulation, mais augmente après 10 ms et au passage d’une baisse de 2 bar.](../../../../../../assets/detente-sonique.svg)

### Entrée en calcul numérique

Une traversée dure Δx₁/c₀. Le maximum accepté exclut les prédicteurs de
Heun. Il inclut l’état de reprise et l’état final. La colonne suivante
porte uniquement sur les prédicteurs. Les pressions de référence ne sont
pas des relevés expérimentaux. La [première campagne](README.md) distingue
le minimum pris sur les deux étages et les erreurs à quatre dates.

<!-- chiffres:heos -->
| Cellules | Traversées | Relais (ms) | Max. accepté (Pa) | Max. prédicteur (Pa) | Max. accepté dès 10 ms (Pa) |
|---:|---:|---:|---:|---:|---:|
| 256 | 0 | 0,000 | 41593,11 | 41811,78 | 591,50 |
| 256 | 32 | 5,555 | 398,67 | 402,07 | 326,46 |
| 256 | 16 | 2,797 | 1248,08 | 1257,73 | 575,27 |
| 512 | 0 | 0,000 | 41757,72 | 41968,62 | 224,13 |
| 512 | 32 | 2,762 | 365,38 | 367,81 | 169,27 |
| 512 | 23 | 1,989 | 654,23 | 659,04 | 151,46 |
| 1024 | 0 | 0,000 | 41838,73 | 42045,59 | 70,52 |
| 1024 | 32 | 1,377 | 359,50 | 361,87 | 62,70 |
| 2048 | 0 | 0,000 | 41879,03 | 42083,81 | 21,38 |
| 2048 | 32 | 0,687 | 356,32 | 358,66 | 26,41 |
| 2048 | 46 | 0,985 | 197,76 | 199,35 | 28,60 |
<!-- fin:heos -->

Les deux règles de relais coïncident à 1 024 cellules. La règle en racine
carrée donne 16, 23, 32 et 46 traversées. Le maximum accepté diminue de
1 248 à 198 Pa. Le départ immédiat reste proche de 42 kPa. Sur les seuls
états à partir de 10 ms, le maximum diminue pour les trois variantes au
raffinement. À 2 048 cellules, la plus petite erreur sur cette fenêtre
revient au départ immédiat. Le résidu relatif le plus élevé des bilans de
masse, de quantité de mouvement et d’énergie reste sous 1,1 × 10⁻¹³.

### Temps de passage sur 2 048 cellules

Les erreurs absolues moyennes ci-dessous sont celles des instants mesurés
depuis l’ouverture dans les calculs, par rapport à la [quadrature de référence](campagne.py).
Elles diffèrent des délais relatifs à PT201 de la [comparaison avec l’expérience](../paroi_reelle/README.md).
La sonde PT201 est exclue ici. La position de la tête peut dépendre de
l’amorce à cette première sonde.

<!-- chiffres:passagesheos -->
| Baisse (bar) | Passages | Immédiat (µs) | 32 traversées (µs) | 46 traversées (µs) |
|---:|---:|---:|---:|---:|
| 2 | 10 | 21,332 | 31,154 | 34,949 |
| 5 | 10 | 12,440 | 14,404 | 11,450 |
| 10 | 9 | 3,162 | 1,935 | 0,660 |
| 15 | 9 | 1,843 | 0,016 | 0,019 |
| 20 | 8 | 8,561 | 0,017 | 0,009 |
<!-- fin:passagesheos -->

Les trois calculs et la référence donnent les mêmes passages avant la fin
de l’intervalle sur les positions traitées. Le décompte commun après le
dernier relais vaut 43 sur la grille à 256 cellules et 46 sur chacune des
trois autres. La variante de 46 traversées améliore les moyennes à 5, 10,
15 et 20 bar, sans compenser le dépassement à 2 bar dans la règle de
décision. Les valeurs sous la microseconde représentent un accord entre
calculs. Elles ne donnent pas la précision des capteurs.

## Reproduction

Depuis ce dossier, dans l’[environnement du banc](README.md#périmètre-et-rejeu),
le [lecteur](raffinement_heos.py) réutilise la [référence indépendante](campagne.py)
et vérifie six trajectoires contre le rapport de la première campagne.
Le [rapport complet](raffinement-heos.json) inclut les maxima temporels,
les bilans et les erreurs moyennes et maximales par niveau.

```sh
python3 -B raffinement_heos.py > heos-rejoue.json
cmp raffinement-heos.json heos-rejoue.json
```
