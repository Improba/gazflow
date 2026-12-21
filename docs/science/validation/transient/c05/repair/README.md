# C05 · Chemins d’alimentation du secteur 110

Pour `hot_2476`, il faut s’écarter d’au moins **deux groupes de décisions**
pour retrouver un chemin de chaque soutirage nommé vers une injection
dans le graphe orienté de GasLib-4197. Pour chacune des **16 nominations
`cold` encore indécises avec déstockage autorisé**, un seul écart suffit
pour ce critère. Trois ensembles minimaux sont établis dans les deux cas.
Un calcul avec frottement et gravité sur les conduites du secteur fournit
la plage de pression nécessaire à chaque entrée étudiée. [Corpus GasLib-4197 v1](https://gaslib.zib.de/data.html)

| Modification étudiée | Groupe concerné | Orientation d’entrée du secteur 110 |
| --- | --- | --- |
| Autoriser le service actif du 110 | `dG_43` | `innode_3189` → `innode_3188` |
| Autoriser l’ouverture de 421 | `dG_395` | `innode_2721` → `innode_2716` |
| Autoriser l’ouverture de 422 | `dG_396` | `innode_2719` → `sink_931`, en sens inverse de l’arc XML |

Les trois variantes ont la même cardinalité. Pour `hot_2476`, chacune doit
être associée à un service actif du 28 (`dG_42`) pour livrer `sink_178`.
La demande à cette sortie est nulle dans les 16 cas `cold`. La comparaison
porte sur l’accessibilité des sorties et ignore la référence CDF sans
équivalent dans le réseau (`valve_22`). Les incompatibilités d’import
éventuelles des modes de dérivation demeurent un sujet de qualification.
[Documentation des décisions GasLib](https://gaslib.zib.de/documentation.html)

## Preuve de minimalité

Le [lecteur](audit.py) reconstruit deux composantes à partir des 4 197 nœuds
et 4 466 liaisons. Il autorise toutes les liaisons dans les deux sens hors
fermetures unanimes et dérivations internes indisponibles. L’aval du 28
se réduit à `sink_178`. Le secteur du 110 compte 29 nœuds et sa frontière
se compose des quatre appareils 110, 413, 421 et 422, tous sous des
groupes distincts et inaccessibles avec les décisions retenues à la lettre.
Aucune des 17 nominations étudiées n’injecte dans cette composante. Le
soutirage y est positif. Rétablir seulement 413 rattache sept nœuds
supplémentaires sans injection, même dans le graphe relâché. Toute
réparation de chemin requiert donc de modifier l’un des trois groupes
du tableau. Quand `sink_178` soutire, son unique frontière impose un
deuxième groupe distinct. [Coupures initiales](../../../../../../scripts/r08-4197/structural.md)

Pour vérifier que cette borne est atteinte, le lecteur fixe la première
décision publiée dans chaque groupe à choix multiple, notamment
`dG_36_d_1` qui ouvre la vanne 375. Il applique les états fermés et les
sens autorisés, écarte les dérivations internes indisponibles et part
des injections positives de chaque nomination. Avec chacun des trois
changements minimaux, et celui du 28 lorsque requis, la recherche
atteint toutes les sorties à soutirage positif. Le témoin à décisions
inchangées laisse quatre sorties du 110 hors d’atteinte, ainsi que
`sink_178` sur `hot_2476`. La joignabilité accorde à chaque arc une
capacité quelconque de son signe déclaré. Elle ne résout ni le partage
de débit ni les pressions sur le reste du réseau.

## Pression d’entrée sur les conduites du secteur

Les 26 conduites, leurs dénivelés et les quatre soutirages proviennent des
fichiers publics. Les conduites forment un arbre de 27 nœuds. Pour chaque
entrée étudiée séparément, la somme des soutirages situés au-delà de
chaque conduite fixe son débit signé. Le modèle prend un gaz homogène
isotherme à 281,15 K avec l’EOS idéale, la masse molaire et la densité
normale de `source_11`, et une viscosité dynamique fixée à
1,1 × 10⁻⁵ Pa·s. L’hypothèse de gaz est locale. La composition des
branches du réseau complet reste à calculer. Le frottement de Darcy
suit Colebrook-White avec transition laminaire turbulente, en conservant
les rugosités publiées. Le calcul conserve la gravité sur chaque pente
et utilise la version sans terme convectif. [Équations stationnaires des conduites](../../../../model/02-pipe.md)

Avec le débit fixé, le carré de la pression vérifie une équation
différentielle linéaire à coefficients constants par conduite. Il
dépend de façon affine et croissante du carré de la pression d’entrée
de l’arbre. Le calcul intersecte les intervalles fournis par les minima
et maxima nodaux et par les plafonds des conduites. Le profil de
pression au sein de chaque conduite est monotone, donc les extrémités
suffisent aussi à vérifier son plafond. Pour 421 et 422, la vanne
ouverte conserve la pression et le trajet laisse le 100 sans débit.
Pour le 110 actif, le gaz passe par le raccord 317 et le 100 également
actif. La propagation d’intervalles prend en compte les pertes fixes
aux brides, la pression minimale d’entrée, la pression maximale de
sortie et les bornes de réduction interne de chacun des deux
régulateurs. [Modèle des organes](../../../../model/03-elements.md)

| Entrée et pression à sa bride externe | `hot_2476`, bar absolus | 16 cas `cold`, enveloppe commune en bar absolus |
| --- | ---: | ---: |
| 110 actif en série avec le 100 | 12,51325 à 101,01325 | 12,51325 à 101,01325 |
| 421 ouverte | 7,01264 à 16,10427 | 7,14804 à 16,10819 |
| 422 ouverte | 7,01393 à 16,10687 | 7,15237 à 16,11192 |

Les valeurs du tableau sont arrondies vers l’intérieur des intervalles.
Les cas `cold` soutirent de 3 754,11 à 4 065,55 m³ normaux/h dans ce secteur,
contre 1 008,8973 m³ normaux/h pour `hot_2476`. Les 51 cas associent à
chaque trajet un état local à débit nominal et une pression d’entrée
dans l’intervalle. Une intégration de Runge-Kutta d’ordre quatre
sur 64 sous-intervalles par conduite vérifie séparément le calcul
analytique des pressions. Le plus grand écart vaut 7,46 × 10⁻⁹ Pa
à l’arrondi supérieur. Les tests refusent notamment une pression de
20 bar au port externe de 421 et un débit maximal du 110 inférieur à
la demande. Le témoin de frottement réduit les soutirages d’un facteur
1 000 pour vérifier la sensibilité de la pression minimale d’entrée.

## Portée pour C05 et C12

Le choix physique dépend de la pression **et** du débit disponibles à
la bride extérieure, à vérifier depuis le reste du réseau. Les entrées
par 421 et 422 exigent une pression extérieure faible, tandis que le
trajet par le 110 utilise la détente en série des deux régulateurs
existants. Un calcul stationnaire réseau devra imposer ensemble les
limites, les modes et les soutirages. Le banc historique tout ouvert
affichait au moins 91,12888 bar à tous les nœuds, ce qui exclut de
reprendre ces pressions comme conditions extérieures d’une variante
421 ou 422.

La preuve de joignabilité et les intervalles locaux portent sur des
états stationnaires hypothétiques après modification documentée des
décisions. Les 16 cas à départ hors équilibre avec déstockage libre
restent indécis sous les décisions d’origine. La comparaison de 24 h
des politiques C05 et la recette de planification C12 demandent un état
initial et un scénario globalement admissibles. [Banc C05](../README.md) · [Autonomie par déstockage](../../../../../../scripts/r08-4197/inventory.md)

## Reproduction

Depuis la racine du dépôt, renseigner `DAT` avec le répertoire local du
corpus complet. Le lecteur valide les empreintes des fichiers utilisés
et le manifeste des 2 859 nominations. L’audit et les six tests
s’exécutent en Python standard, avec le corpus en lecture seule.
L’attribution et la licence figurent dans la [fiche A/B](../../../../../../scripts/r08-4197/README.md).

```sh
a=docs/science/validation/transient/c05/repair
python3 -B "$a/audit.py" "$DAT"
DAT="$DAT" python3 -B -m unittest discover -s "$a" -v
```

Le rapport JSON obtenu par ce rejeu porte l’empreinte SHA‑256
`faf2b9dee4a7f28a741b6f878fa97810e5fe4d1ec6861836941993abb1dcb95d`.
Les décisions et les témoins négatifs sont contrôlés par les tests.
Les derniers chiffres des résultats flottants peuvent dépendre de la
bibliothèque mathématique.
