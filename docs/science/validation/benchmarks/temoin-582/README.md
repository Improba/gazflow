# GasLib-582 en charge pendant douze heures

Ce banc complémentaire mesure un **transitoire synthétique à commandes imposées**.
Les 582 nœuds, 609 branches et 278 conduites du [banc D14](../d14-full-networks/README.md)
sont conservés. Les cinq stations ont leurs raccordements d’origine. La
question est de savoir si les cinq peuvent comprimer pendant douze heures,
à quel coût de calcul et avec quel écart entre les maillages.

[La variante `directed`](#rejeu-sur-fe2a512-le-20-décembre-2026) intègre
les douze heures en **2,358 s de médiane** sur deux fils au rejeu
du 20 décembre 2026 avec `fe2a512`. Elle satisfait les contrôles de
raffinement, les limites nodales et les contrôles de ports décrits plus bas.
La circulation interne à travers la station 5 est importante. Ce témoin
mesure le travail numérique d’une simulation en charge. Toute conclusion
sur la consommation d’un exploitant nécessiterait de véritables cartes
de machines, les décisions combinées et une nomination vérifiée.

## Périmètre du rapprochement avec l’article

La [section 4 de Domschke, Kolb et Lang](https://link.springer.com/article/10.1007/s00186-021-00765-7#Sec4)
décrit un départ stationnaire, six sorties variables et cinq stations pilotées.
L’équation (22) combine énergie et écart à des cibles de pression aux sorties
9, 113, 116 et 122. La section fournit des courbes, sans donner la nomination
et la décision CDF complètes ni les séries numériques de commandes et de
cibles nécessaires à un rejeu identique.

Le banc reprend l’horizon, le réseau, les sorties et les quatre sondes.
Les débits, les rapports de pression, la géométrie des rampes et les choix
de vannes ci-dessous sont des hypothèses locales. Les commandes de l’article
portent sur la hauteur adiabatique. Ici, le solveur déduit la hauteur et la
puissance d’arbre de la commande de rapport entre ports. Aucune optimisation,
aucune pénalité de pression et aucun temps relatif au logiciel des auteurs
ne sont calculés. Leur référence à 20 s et 250 m est plus fine que les
maillages de cette expérience. Les critères de ce banc ne changent aucune
validation existante.

## Hypothèses vérifiables

Le [programme Rust](../../../../../back/crates/gazflow-io/examples/temoin_582.rs)
réutilise le chargement, l’inventaire et la conversion SI de D14. Il vérifie
la topologie et transmet les empreintes des fichiers locaux GasLib-582.net
et GasLib-582.cs au [lecteur](audit.py). Les données brutes restent locales.

- Méthane pur isotherme à 288,15 K. Table GERG-2008 D14 de 1 à 250 bar
  absolus, 121 points. État stationnaire recalculé sur le maillage de
  chaque essai. Assemblage parallèle et TR-BDF2 à pas imposé, sans adaptation
  locale de la taille des pas. Tous les états acceptés sont restitués.
- Sauf adaptation de `balanced` et de `directed`, les 123 sorties constantes
  soutirent chacune 0,4 kg/s. La source 1 injecte
  0,4 kg/s. La source 14 fixe la pression et couvre le solde d’injection et
  la variation du stock. Les autres entrées sont à débit imposé nul, sauf
  les deux alimentations supplémentaires de `directed`.
- Le niveau adimensionnel `x` suit les valeurs 0, 1, −0,5, 0,75, −1, 0,5 et 0
  toutes les deux heures par interpolation linéaire. Les soutirages variables
  valent `2 + a × x` en kg/s. Le débit total demandé varie de 59,4 à 63 kg/s
  avant adaptation des sorties à basse pression.

| Sortie | 5 | 9 | 21 | 113 | 116 | 122 |
|---|---:|---:|---:|---:|---:|---:|
| a en kg/s | 0,60 | 0,50 | −0,30 | 0,40 | 0,35 | 0,25 |

Les variantes actives précédant `directed` ferment les vannes 1, 7, 10, 11, 20 et 25 et
conservent la vanne 9 ouverte pour alimenter la sortie 21 et l’aspiration
de la station 4. Les vannes 7, 10 et 11 évitent les retours parallèles sur
cette station. Les trois premières stations relient les mêmes deux groupes
de pression. Une commande commune et des poids identiques déterminent le
partage. Les rapports entre ports valent `1,05 + 0,004 × x` pour 1 à 3,
`1,04 − 0,002 × x` pour 4 et `1,01 + 0,001 × x` pour 5.

Les cinq machines équivalentes utilisent le modèle générique de rendement
adiabatique 0,8. Pour un rapport interne entre 1 et 1,5, l’enveloppe
synthétique va de 0 à 500 kg/s avec un plafond de 30 MW par station.
Les pertes terminales déclarées sont conservées. Les cartes des machines,
les entraînements, la consommation de combustible et les choix combinés
CDF restent hors de l’essai. Une station arrêtée, à débit nul, à puissance
nulle ou en violation de son enveloppe invalide le témoin actif.

| Variante | Ancre absolue | Réglages |
|---|---:|---|
| `regulated` | 63 bar | Cinq stations et détentes, estimation initiale des pressions aval |
| `split` | 63 bar | Mêmes commandes et amorçage séparé des antennes |
| `smooth` | 63 bar | Amorçage séparé et pilotage des stations lissé |
| `balanced` | 63 bar | Même pilotage lissé, charge réduite sur les sorties à basse pression |
| `directed` | 63 bar | Cas `balanced` avec alimentation et vannes réorientées pour les sens de débit publiés |
| `active` | 55 bar | Cinq stations avec réducteurs D14 |
| `passive` | 55 bar | Témoin de diagnostic avec positions D14 et sans compression |

Dans D14 synthétique les réducteurs 1 et 2 sont fermés, les autres en
dérivation. Chaque variante à 63 bar ferme aussi les 8 et 11 et reprend
cinq consignes [C07](../../nominations/c07/cold-3104-commands.json).
Les réducteurs 7, 9, 10, 13 et 15 visent respectivement 38, 13, 3,6, 7 et
7,6 bar absolus. Dans `regulated`, chaque consigne sert aussi d’estimation
initiale de Newton sur son antenne aval. L’ancre à 63 bar tient compte du
minimum de 61,91325 bar au nœud interne 3. La variante `active` peut
dépasser les limites des antennes à basse pression. Le lecteur signale
les nœuds concernés. Une intégration complète ne démontre ni l’admissibilité
des pressions ni celle d’une nomination.

### Variantes après le premier essai

Les essais `split`, `smooth`, `balanced` et `directed` calculent une amorce stationnaire
supplémentaire sur les cinq antennes de détente. Chaque réducteur doit
séparer du réseau amont un sous-arbre sans aucune ancre de pression. La
charge de tête est la somme algébrique des soutirages de ce sous-arbre,
avec les sous-antennes incluses. Les réducteurs 7, 9, 10, 13 et 15 desservent
respectivement 95, 21, 18, 3 et 16 sorties, dont certaines en cascade.
Pendant l’amorçage, chaque réducteur est fermé. Sa consigne de pression
est appliquée à son port aval, et sa charge de tête est soutirée au port
amont. L’état obtenu fournit les pressions aux nœuds et dans les conduites
ainsi que les débits initiaux. Les cinq réducteurs sont ensuite reconnectés,
les conditions auxiliaires supprimées et le calcul stationnaire complet
est repris avant le démarrage du transitoire.

Dans `smooth`, `balanced` et `directed`, les six soutirages variables restent identiques.
Pour les seuls rapports de station, le niveau `x` est remplacé par
`(1 − cos(2πt / 43 200)) / 2` aux instants multiples de 300 s avec
interpolation linéaire entre ces points, même aux pas de 150 et 75 s.
Cette commande réduit les changements brusques de pente et couvre une
plage de pilotage plus petite que celle du premier essai. Dans `balanced`
et `directed`, les 18 sorties dont la borne haute est inférieure à 4,2 bar
soutirent chacune 0,1 kg/s. La demande totale est alors de 54 à 57,6 kg/s.
Ces cas exploratoires ont été définis après le constat d’échec du premier
essai. Ils conservent les seuils et font l’objet de décisions distinctes.

### Correction des sens de circulation

Le contrôle indépendant des branches a motivé `directed`. Cette variante
conserve les soutirages, le pilotage des stations, les cinq détentes et
l’amorçage séparé de `balanced`. Les vannes fermées sont désormais les
1, 2, 7, 9, 20, 25 et 26. Les 10 et 11 sont ouvertes. La source 10 injecte
12 kg/s afin d’alimenter l’aspiration de la station 4 par le sens autorisé
de la vanne 10. La source 18 apporte 5 kg/s du côté amont des conduites
275, 273 et 278. La source 14 continue d’équilibrer le réseau principal.
Le réducteur 6 est fermé et le retour emprunte le 23.

Le réducteur 3 est également fermé. Son aval ne dessert que la conduite 7
en impasse, entre `innode_26` et `innode_25`, sans soutirage. Cette branche
reste maillée dans un îlot de deux nœuds, avec une pression de 10 bar à
`innode_26` correspondant à la consigne C07. Le lecteur contrôle que le
débit d’ancrage de cet îlot reste nul à 10⁻⁶ kg/s près. Le graphe d’entrée
compte toujours 582 nœuds, dont 580 dans la composante principale.

## Contrôles et décision

Le [protocole](protocol.json) fixe les seuils locaux. Les mesures portent sur
`simulate` uniquement, après le chargement, la préparation des tables, le calcul
stationnaire et la création de l’état initial. L’extraction du JSON est exclue.
Le temps d’initialisation est fourni séparément. La décision `time_ok` requiert
au moins trois passages de la même variante à 300 s et 2 km, avec des trajectoires
identiques et le même nombre de fils. Le budget exploratoire est strictement
inférieur à 5 s sur la médiane des passages, soit la moitié du budget D14 à
24 h. Il ne préjuge pas du passage à 24 h.

Le lecteur vérifie les dates de zéro à 43 200 s, les six débits imposés
à 10⁻⁶ kg/s près, le résidu du rapport de pression aux ports à 1 Pa près,
l’activité des cinq stations et la présence de toutes les valeurs finies.
Il exige une variation de stock d’au moins 1 kg et une variation d’au moins
1 Pa sur l’une des quatre sondes. Le bilan conserve le signe positif pour
une entrée nette. À chaque date, le lecteur confronte la différence de
stock à la masse nette cumulée aux frontières selon la quadrature du moteur.
Il contrôle aussi le résidu cumulé du solveur. Les deux maxima absolus
doivent rester sous 10⁻³ kg et le résidu maximal de continuité locale sous
10⁻⁶ kg/s.

L’énergie mécanique d’arbre par station est intégrée par trapèzes sur tous
les instants de sortie, état initial compris. Les contrôles temporels
comparent 300 à 150 s, 150 à 75 s et 300 à 75 s à 2 km. Le contrôle spatial
compare 2 km à 1 km à 150 s. Les maxima aux instants communs portent sur
toutes les pressions nodales (1 000 Pa), tous les débits de branche dans
leur orientation stockée (0,25 kg/s) et le stock absolu (100 kg). L’écart
d’énergie est rapporté à l’énergie intégrée la plus fine de chaque station
et limité à 0,5 %. Ces comparaisons mesurent la sensibilité de la solution.
Elles ne bornent pas l’erreur par rapport à une solution exacte.

`active_witness_ok` exige une variante active, le temps accepté, tous les
raffinements et les contrôles numériques. `published_node_pressure_bounds_ok`
vérifie séparément les plages nodales de la topologie à chaque instant.
Un résultat faux oblige à signaler le défaut pour toute interprétation
physique. Avec l’option `--net`, [le contrôleur XML](xml_limits.py) relit
séparément les bornes du fichier d’entrée après vérification de son empreinte.
Il compare les 609 débits de branche signés dans l’orientation du fichier et,
pour les relevés récents, les 160 débits nets de terminal. Les débits normaux
en milliers de m³/h sont convertis avec la masse volumique normale de méthane
du chargement D14 (0,7174442220849302 kg/m³ mesuré sur `directed`). Les bornes de pression des conduites sont contrôlées
aux deux ports, celles des stations et réducteurs à l’entrée et à la sortie
si déclarées. Le différentiel est contrôlé en valeur absolue. Les résidus
de débit et de pression sont comparés aux mêmes seuils de 10⁻⁶ kg/s et
1 Pa. Ce contrôle supplémentaire est postérieur au premier essai. Il
n’évalue ni les débits de sortie distincts des conduites avec stockage ni
les extrema de pression à l’intérieur des mailles. Il ne valide aucun
contrat de livraison. Le verdict `all_checks_ok` requiert aussi le passage
de ces contrôles XML. Les deux premières séries enregistrées ne comportent
pas les débits nets de terminal, leur contrôle vaut `null`. La variante
passive ne peut jamais valider le témoin actif.

## Mesures

Sur deux fils Rayon en release, `regulated` s’est arrêté avant le premier
pas. L’initialisation stationnaire n’a pas convergé après stagnation de Newton
et épuisement des itérations de poursuite pseudo-transitoire. Cette observation
ne démontre pas l’impossibilité du réglage.

Dans [le relevé actif à 55 bar](active.json), le temps médian de 2,302 s
satisfait le budget. Les cinq stations ont comprimé pendant les 144 pas de
300 s. L’énergie d’arbre atteint 3 155,89 kWh et l’étendue du stock atteint
16,18 t. Le résidu de masse maximal vaut 1,24 × 10⁻⁷ kg. Les quatre sondes
restent dans leurs plages. **60 autres nœuds sortent de leurs limites**,
dont la sortie 58 de 49,88 bar. Aux instants communs des pas de 300 et 75 s,
les maxima atteignent 464 Pa, 1,180 kg/s et 116,46 kg, avec un écart relatif
maximal d’énergie de 0,0554 %. Le débit et le stock dépassent les seuils.
Le contrôle spatial passe. Ce premier essai reste donc rejeté.

Lors de l’amorçage de `smooth`, Newton s’est arrêté après 55 itérations.
Le résidu normalisé dominant de 0,01375 porte sur la quantité de mouvement
de `pipe_82[2]` en aval du réducteur 10. Le débit demandé par cette antenne
passe de 7,2 à 1,8 kg/s dans `balanced`.

[Le relevé `balanced`](balanced.json) atteint une médiane de 2,408 s, avec
les cinq stations actives et les 582 nœuds dans leurs plages. L’énergie
mécanique est de 3 583,39 kWh. La sensibilité aux raffinements satisfait
les seuils fixés. Le contrôle complémentaire sur les branches détecte
cependant cinq sens de débit inversés sur les conduites 273, 275 et 278,
la vanne 9 et le réducteur 6. Le réducteur 3 en dérivation dépasse aussi
sa borne de pression aval de 20,12 bar. Ces résultats expliquent pourquoi
ce témoin ne suffit pas pour examiner l’admissibilité du réseau.

### Relevé historique avec contrôle des sens de débit

[Le relevé historique `directed`](directed.json), disponible avant
le rejeu du 20 décembre 2026, porte sur la version optimisée des
tables de gaz et de la viscosité, en release, avec deux fils Rayon et
un quota de deux processeurs. Les trois passages à 300 s et 2 km ont
pris 2,613 s, 2,983 s et 2,741 s. Les trajectoires exportées sont
identiques. Les 896 cellules ont été intégrées en 144 pas et 288 étages
implicites, sans rejet. Les 582 pressions nodales restent entre 2,284 et
66,490 bar absolus et dans les bornes individuelles du réseau. Les 609
contrôles de branche et les 160 contrôles de débits aux frontières ne
détectent aucun dépassement, y compris dans les quatre comparaisons.

| Comparaison | Pression maximale en écart (Pa) | Débit maximal en écart (kg/s) | Stock maximal en écart (kg) | Écart maximal d’énergie par station (%) |
|---|---:|---:|---:|---:|
| 300 et 150 s | 9,323 | 0,004509 | 1,677 | 0,000535 |
| 150 et 75 s | 10,033 | 0,005909 | 0,463 | 0,000166 |
| 300 et 75 s | 3,561 | 0,004528 | 2,054 | 0,000701 |
| 2 km et 1 km à 150 s | 0,010 | 0,000025 | 0,204 | 0,000000323 |

Le raffinement à 1 km compte 1 605 cellules. Les écarts ne diminuent
pas tous de façon monotone, ce qui exclut d’en déduire un ordre de
convergence. Le résidu maximal de masse sur les six passages reste sous
8,63 × 10⁻⁸ kg. Au pas de 300 s, le stock varie de 11,973 t entre minimum
et maximum et gagne 52,681 kg sur douze heures. La source 14 injecte
entre 36,162 et 40,567 kg/s. Le débit absolu du second ancrage reste sous
10⁻¹⁵ kg/s.

L’énergie cumulée aux arbres est de **3 555,41 kWh**. La station 5 en
représente 2 467,22 kWh et comprime de 101,55 à 106,46 kg/s, davantage
que le soutirage total. Le maillage du réseau permet cette circulation
interne. Cette configuration imposée n’établit aucune efficacité
énergétique ni faisabilité du catalogue de machines.

### Rejeu sur `fe2a512` le 20 décembre 2026

| Pas et maillage | Simulation 1 en s | Simulation 2 en s | Simulation 3 en s | Médiane en s |
|---|---:|---:|---:|---:|
| 300 s, 2 km | 2,322 | 2,358 | 2,437 | 2,358 |

Les trois passages sur deux fils Rayon forment une série sans
appariement avec le relevé historique. Chaque passage nominal atteint
43 200 s en 144 pas et 288 étages implicites, sans rejet, avec
896 cellules. Les six passages de la campagne reproduisent les
trajectoires et les raffinements du relevé historique. Les contrôles
numériques, les plages de pression nodales, les contrôles des
609 branches et des 160 terminaux passent. Le budget exploratoire
de 5 s est satisfait au maillage et au pas de référence.
[Relevé compact et contrôle des mesures](../d14-full-networks/README.md#comparaison-directe-sur-le-135-20-décembre-2026)

## Rejeu

Préparer les données non versionnées selon les instructions D14. Depuis le
répertoire `back` du conteneur backend, en respectant le quota CPU attribué,
lancer les tests et la compilation. Adapter seulement le chemin du binaire
si le conteneur définit un autre répertoire de compilation.

```sh
cargo test --release --locked -p gazflow-io --example temoin_582
cargo build --release --locked -p gazflow-io --example temoin_582
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1
exe="${CARGO_TARGET_DIR:-target}/release/examples/temoin_582"
mode=directed
net="$PWD/dat/GasLib-582.net"
out="$(mktemp -d)"
"$exe" 300 "$mode" >"$out/300a.json"
"$exe" 150 "$mode" >"$out/150.json"
"$exe" 75 "$mode" >"$out/75.json"
"$exe" 150 "$mode" 1000 >"$out/150fine.json"
"$exe" 300 "$mode" >"$out/300b.json"
"$exe" 300 "$mode" >"$out/300c.json"
cd ../docs/science/validation/benchmarks/temoin-582
python3 -B -m unittest -v test_audit
python3 -B audit.py --net "$net" "$out"/*.json
```

Conserver stderr pour tout calcul interrompu. Sans sortie complète, écarter
le fichier vide et traiter chaque autre variante dans un répertoire distinct.
Un seul fichier complet suffit au diagnostic. Avec une série incomplète,
la décision concernée vaut `null`. L’analyseur retourne zéro seulement
lorsque le témoin actif passe les contrôles numériques et temporels, les
plages nodales, les contrôles de branche et ceux des terminaux.
