# R08 · Les 2 859 nominations de GasLib-4197 v1

**Aucune des 2 859 nominations ne permet un départ stationnaire conforme
aux décisions et dérivations publiées, sous leur lecture stricte.** Le
régulateur 110 suffit à les écarter toutes. Changer de nomination dans
cette archive ne débloque donc pas la journée C05.

Un [calcul distinct du stock extractible](inventory.md) examine un départ
hors équilibre et l’autorisation d’une baisse de stock sur 24 h.

## Lecture des fichiers

La [documentation GasLib](https://gaslib.zib.de/documentation.html)
impose une décision par groupe. Le
[schéma des décisions, p. 163](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=163)
rend le mode obligatoire lorsqu'il est précisé pour un appareil ouvert.
Le [schéma du réseau, p. 90](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=90)
exclut la dérivation interne quand `internalBypassRequired="0"`.
[Schmidt et al., §2.1.7 et §2.2.1](https://www.mdpi.com/2306-5729/2/4/40)
précisent le nombre de nominations et distinguent la dérivation modélisée
dans le régulateur de celle déjà représentée dans la topologie.

Une dérivation en service peut transporter du gaz. Le conflit vient de
l'absence de chemin autorisé pour le faire passer. Les groupes 42 et 43
imposent chacun une dérivation, respectivement au 28 et au 110. Les deux
appareils excluent la dérivation interne. Les [coupures](structural.md)
écartent tout chemin externe vers leur aval, pour le 110 après les
fermetures obligatoires 413, 421 et 422. Le raisonnement reste valable
en accordant toute liberté aux autres commandes et en laissant de côté
la référence absente à `valve_22`.

## Résultat par famille

Chaque colonne compte les nominations présentant le témoin indiqué.
Une même nomination peut figurer dans plusieurs colonnes.

| Famille | Nominations | Conflit 28 | Conflit 110 | Ouverture inverse nécessaire au 375 |
|---|---:|---:|---:|---:|
| cold | 699 | 683 | 699 | 0 |
| cool | 584 | 584 | 584 | 29 |
| hot | 452 | 452 | 452 | 436 |
| mild | 464 | 456 | 464 | 53 |
| warm | 660 | 660 | 660 | 647 |
| Total | 2 859 | 2 835 | 2 859 | 1 165 |

Les 24 cas sans soutirage à `sink_178` échappent au témoin du 28.
Pour chacun d'eux, comme pour le reste du corpus, les 29 nœuds derrière
le 110 ne reçoivent aucune injection. La somme des soutirages aux sorties
10, 929, 930 et 931 atteint son minimum sur `warm_0327` avec
303,551401443 m³ normaux/h. Seuls les signes et la positivité des
masses volumiques interviennent dans la preuve de déficit massique.

Pour la vanne 375, le contrôle considère les 17 sorties et quatre sources
du secteur, y compris les débits nuls de `hot_2476`. Si les régulateurs
52 et 84 ne peuvent débiter qu'en sens direct, les 1 165 cas avec
soutirage et sans injection imposent `dG_36_d_1`, avec débit de
`sink_89` vers `innode_3137`. Les 1 694 autres cas restent indécis sur
cette vanne. Le contrôle par signe ne compare pas des volumes de gaz de
densités potentiellement différentes.

## Portée sur une journée

En maintenant une de ces nominations et les fermetures obligatoires,
le secteur du 110 perdrait strictement de la masse sur 24 h. Le retour
au stock initial **dans ce secteur** est donc également exclu, même si
le stock global du réseau pouvait se rétablir. Cette preuve ne chiffre
pas l'autonomie d'un secteur qui puiserait dans ses conduites à partir
d'un état initial indépendant. Elle ne s'étend pas aux essais avec une
liaison idéale ajoutée, un mode modifié ou des vannes rouvertes. Toute
telle étude doit préciser ses écarts au réseau ou aux décisions publiées.

## Reproduction

Utiliser le [corpus complet v1](https://gaslib.zib.de/data.html).
Le seul fichier de nomination du corpus d'import minimal ne suffit pas.
Depuis la racine du dépôt, après récupération complète avec
`./scripts/fetch_gaslib.sh GasLib-4197`, fournir à `DAT` le chemin de
`back/dat` et à `OUT` un répertoire existant hors dépôt.

```sh
python3 -B scripts/r08-4197/test_structural.py "$DAT"
python3 -B scripts/r08-4197/test_nominations.py "$DAT"
python3 -B scripts/r08-4197/nominations.py "$DAT" > "$OUT/nominations.json"
(cd "$DAT/Nominations-4197-v1-20220119" && export LC_ALL=C && sha256sum *.scn | sha256sum)
```

Le [lecteur](nominations.py) reconstruit les trois coupures sur les XML
vérifiés du [premier audit](structural.py). Il relit ensuite les 1 020
débits de chaque nomination. Leur signe tient compte du type d'entrée
ou de sortie. L'empreinte SHA-256 du manifeste trié, noms compris, vaut
`8f775c6815c628fd0cede884dff7e179f3f46e89bc3da6656fd1c18738b64f6a`.
Une archive partielle ou altérée invalide le relevé. Le code de retour 0
signale un audit achevé. La liste `not_excluded_by_bypass_cuts` est vide.
Un éventuel élément de cette liste resterait à vérifier hydrauliquement.
Les [tests](test_nominations.py) couvrent entre autres le cas d'une
injection malgré une somme volumique positive. Attribution et licence
GasLib dans la [fiche A/B](README.md).
