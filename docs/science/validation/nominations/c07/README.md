# NoVa C07 · classement des choix et rejeu stationnaire

C07 ajoute deux points d’entrée de `gazflow-study`. `nova::ranked::search_fixed_choices` exécute le calcul stationnaire sous commandes fixées. `nova::PreparedSearch::ranked_report`, disponible avec `nlp-ipopt`, optimise localement les variables continues d’une configuration déjà fixée. Les deux méthodes acceptent une `ChoicePlan` et un `Ranker` facultatif. Aucun changement de route ni de configuration de déploiement.

## Contrat et portée

- L’application définit les groupes et renseigne leurs alternatives avec des commandes natives `Switch`, les indisponibilités, les charges fixes, les tarifs, le traitement du combustible et les tolérances du rejeu. Les plafonds de propositions, de rejeux et de parcours sont explicites.
- Le classement reçoit `gazflow-discrete-ranking/v1`, une empreinte de l’étude avec le mode de calcul et les paramètres, des identifiants, des poids approximatifs, les incompatibilités de commandes et les éventuels débits approximatifs par groupe. La réponse contient la version, l’empreinte et un identifiant par groupe. GazFlow résout de nouveau les commandes à partir du plan. Une réponse invalide, indisponible, épuisée ou déjà visitée rend la main à l’énumération native dans le budget restant.
- Une simulation stationnaire fournit un candidat continu. Le vérificateur indépendant refait le calcul avec l’EOS directe et contrôle la nomination, l’équilibre, les enveloppes d’ouvrages et le combustible. Un refus est journalisé pour la combinaison concernée. Le meilleur résultat est pris parmi les points effectivement vérifiés et évaluables.
- L’objectif de puissance est l’entrée électrique plus le débit de combustible multiplié par son PCI, en W. Le coût horaire vaut la somme des charges fixes et des deux puissances converties en kW multipliées par leurs tarifs par kWh. Un point vérifié sans données d’entraînement suffisantes restitue un statut de vérification et un objectif indisponible. Le chemin local IPOPT conserve sa recherche interne de puissance d’arbre. Les tarifs servent à départager les points obtenus. Le minimum continu du coût pour une configuration reste à établir.
- Le modèle linéaire en nombres mixtes de l’adaptateur impose une alternative par groupe, les incompatibilités de commandes et, le cas échéant, les débits fictifs de la [formulation C06](../c06/README.md). Il exclut les configurations déjà rejouées. HiGHS utilise un fil, la graine zéro, un écart relatif nul, une seconde et 128 nœuds par proposition. Le classement économique ne fournit aucune borne certifiée sur le coût hydraulique. L’absence de point vérifié décrit le résultat de la recherche sous les hypothèses et budgets publiés.

## Référence R09

Le [témoin C06](../c06/cas-r09.json) prescrit 40 kg/s à la sortie, avec 3 MPa absolus à l’entrée. Les deux machines du nominal fournissent la même pression à la livraison, 4 076 138,065 Pa absolus. Les tests comparent le débit à 10⁻⁸ kg/s près et la pression à 0,01 Pa près. Les tarifs variables y sont nuls pour retrouver les charges fixes indépendantes de 12 et 15 unités horaires. L’ordre de référence essaie volontairement la machine de secours en premier pour vérifier l’effet du classement à budget d’un rejeu. L’ajout d’une vanne d’isolement en série produit un sixième témoin avec quatre choix.

| Témoin | Coût exhaustif | Coût natif au budget mixte | Coût mixte | Rejeux exhaustifs / mixtes |
| --- | ---: | ---: | ---: | ---: |
| Nominal | 12 | 15 | 12 | 2 / 1 |
| Machine économique indisponible | 15 | 15 | 15 | 1 / 1 |
| Pression terminale minimale de 4,3 MPa absolus | Aucun | Aucun | Aucun | 2 / 2 |
| Deux machines indisponibles | Aucun | Aucun | Aucun | 0 / 0 |
| Machine économique limitée à 1 MW | 15 | 15 | 15 | 2 / 2 |
| Vanne fermée favorisée par le modèle mixte | 12 | 12 | 12 | 4 / 4 |

La vanne fermée prend les deux premières places dans le classement. Les deux propositions échouent au rejeu. Au plafond de 1 MW, le coût de 12 ne peut pas être retenu et le rejeu de la machine de secours ramène le coût à 15. Le test sans SciPy retrouve les contrôles et les coûts du chemin natif. Ces mesures portent sur le nombre de rejeux du témoin et sur l’ordre de visite.

## Nominations publiques

Recettes et limites de pression, débit et combustible inchangées. Ce contrôle utilise le chemin d’énumération et IPOPT existant. Les nominations publiées n’apportent pas les tarifs du témoin R09.

| Recette | Verdict après rejeu | Configurations examinées | Entrées au chemin non linéaire | Combustible vérifié |
| --- | --- | ---: | ---: | ---: |
| GasLib-11 jour | Point vérifié | 9 | 1 | 0 kg/s |
| GasLib-11 pointe | Point vérifié | 9 | 1 | 0,4361111111 kg/s |
| GasLib-40 | Point vérifié | 1 | 1 | 0 kg/s |
| GasLib-582 `mild_618` | Aucun point vérifié | 76 | 6 | |
| GasLib-582 `cold_13` | Aucun point vérifié | 76 | 3 | |
| GasLib-582 `warm_95_2051` (corpus 95 %) | Aucun point vérifié | 76 | 3 | |

Le [journal mild_618](mild-618-journal.csv) conserve les 76 paires `dG_1` et `dG_2`, leur verdict et leur motif. On relève 58 coupures de capacité de masse, 12 bilans de composantes, un défaut d’assemblage du NLP et cinq recherches locales sans point vérifié. La meilleure somme normalisée de violations de phase I valait 0,2108398062. Le cas `warm_95_2051` est une nomination officielle du corpus 95 %. `cold_13` conserve les 76 mêmes combinaisons, avec 61 coupures de masse, 12 bilans de composantes et trois recherches locales sans point vérifié. La [fiche MINLPLib du cas cold13](https://minlplib.org/gastrans582_cold13.html) porte sur un modèle GAMS et un encodage différents. La recette à commandes fixes ci-dessous apporte le premier point vérifié sur une autre nomination de ce réseau.

Le second passage sur `mild_618` retrouve les 76 décisions, leur ordre, les motifs et le meilleur résidu normalisé. Sur le dernier essai `d1/d3_5a_1`, la somme normalisée des violations passe de 13,730399 à 6,766117, toujours sans point retenu. La cause de cet écart numérique reste à déterminer. Le journal conserve la première observation.

Les essais GasLib-582 utilisent les fichiers publics de la livraison v2 du 29 novembre 2021, attribués à l’équipe GasLib. Les nominations indiquent une licence Creative Commons Attribution 3.0 Unported. Le journal contient uniquement des résultats dérivés. [GasLib](https://gaslib.zib.de/data.html) · [Publication de référence](https://doi.org/10.3390/data2040040) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

```text
f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3  GasLib-582-v2-20211129.net
cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df  GasLib-582-v2-20211129.cs
0f46c55da225dabf363b9faea9b481fff1b2d6deaac12672f7ea836722b3d9ca  GasLib-582-v2-20211129.cdf
112c24b95159cbbfd4619c294c04ecf5861022ff35d9d21f63908802937aeb9a  Nominations-582-v2-20211129/nomination_mild_618.scn
eb1598e852493e73772d0f99bb0e20879a387a2f3d7cd1c4ac6efb3326191e4d  Nominations-582-v2-20211129/nomination_cold_13.scn
438639e4165c0aaa1df71d8901a620467bc107918acb45180c1431b1515a4ac8  Nominations-582_95-v2-20211129/nomination_warm_95_2051.scn
```

## Point vérifié sur GasLib-582

La [recette `cold_3104`](cold-3104.json) et ses [commandes initiales](cold-3104-commands.json) utilisent la nomination originale à 100 %, les cinq stations à l’arrêt et les débits imposés, ancre comprise. Le choix des consignes est une hypothèse d’étude. La recherche `--fixed-controls --published-only` classe les combinaisons par nombre de stations en service, puis par score de pression. Le budget de cinq calculs donne un plafond de découverte de 80. Parmi les 76 combinaisons examinées, 12 échouent au bilan de composante et 55 au filtre de capacité. Le premier calcul hydraulique, `dG_1=d1` et `dG_2=d1_3`, donne un point vérifié. Huit combinaisons restent sans calcul hydraulique. Un essai avec un budget d’un calcul et 16 combinaisons découvertes donne le même point.

### Construction et contre-épreuves

Les 4 227 nominations du corpus et leurs variantes publiques à 95 % ont servi au tri initial. On cherche une alimentation de `sink_122` à au moins 74,01325 bar absolus en séparant les branches limitées à 71,01325 bar. La station 5 est arrêtée, `controlValve_21` alimente sa zone amont à débit nul et `controlValve_6` dessert la branche haute pression. Le tri privilégie les apports nets nuls côté sources 26 et 27 et des transferts modérés entre zones. C’est une exploration des entrées, sans mesure réservée à la validation.

- Sur `mild_485`, la pression flottante initialisée au niveau amont dépassait cinq bornes de sortie à soutirage nul. L’initialisation par les consignes aval supprime ces cinq dépassements. Le contrôle complémentaire du XML relève toutefois 8 364 851,71 Pa à la sortie du régulateur 2 fermé pour une borne de service de 7 401 325 Pa. Le témoin retenu satisfait aussi les bornes de port lorsque les ouvrages sont fermés.
- Sur `warm_2526`, la configuration `d1` et `d1_2` laisse `sink_122` à 305 296,96 Pa sous le minimum. Le déficit atteint encore 169 754,27 Pa sur la variante officielle à 95 %. Ces essais ne concluent pas à une impossibilité.
- Sur `cold_3104`, `d1_3` ferme la vanne 2. La branche de la source 28 dessert le régulateur 6 avec 222,019783 kg/s, celle de la source 1 alimente le régulateur 1 avec 113,984556 kg/s. La sortie 109 reçoit les débits des régulateurs 18 et 19, respectivement 32,129513 et 89,682944 kg/s, le second en by-pass. Avec 65 et 56 bar absolus aux régulateurs 5 et 18, il manquait 324 953,88 Pa à `innode_3`. La recette utilise 71,5 et 61 bar. Les régulateurs 1 et 6 sont grands ouverts. Leurs consignes de 86 et 81 bar ne sont pas atteintes. Les pressions aval de 62,11948 et 80,77940 bar correspondent aux pressions disponibles après pertes. Le [modèle de régulation](../../../model/03-elements.md) décrit cette saturation.

### Couverture du point

Le calcul et le rejeu sont isothermes à 288,15 K avec Gaz H, GERG-2008 direct et frottement de Colebrook-White. Le rejeu réassemble les équations à partir des commandes et de la nomination. Il converge au point proposé sans correction, avec un résidu adimensionné de 1,98 × 10⁻¹⁰ et un déséquilibre relatif de masse de 1,05 × 10⁻¹⁶. Les seuils restent 1 Pa, 10⁻⁶ kg/s et 10⁻⁶ en relatif pour la comparaison du candidat au rejeu. Les trois circulations indéterminées des liaisons idéales 61, 71 et 73 sont fixées à zéro et signalées.

| Contrôle | Résultat |
| --- | --- |
| Composante rejouée | 568 nœuds, 586 arcs, 159 frontières et 5 474 marges vérifiées |
| Débit total livré et combustible | 381,40867278 kg/s et 0 kg/s |
| Pression de `sink_122` | 7 871 006,23 Pa absolus |
| Plus petite marge de pression nominée | +31 325 Pa à `source_28`, ancre fixée à 8 390 000 Pa absolus |
| Écart maximal aux débits nominés et déséquilibre nodal maximal | 2,85 × 10⁻¹⁴ kg/s au plus pour chacun |
| État complété analytiquement | 582 nœuds, 609 arcs et 160 frontières |

Le [contrôle indépendant](check-582.py) repart des XML. Les six îlots hors service contiennent 14 nœuds, dont la seule frontière `sink_21` nominée à zéro. Le choix de 5 MPa absolus partout et du débit nul y constitue une solution analytique. Les huit liaisons internes sont des `shortPipe` entre nœuds de même altitude. Les onze vannes et quatre stations restantes sont fermées ou arrêtées par les décisions publiées. Aucune conduite dissipative n’est omise. Le contrôle rejette tout autre type de liaison ouverte sur ces îlots. Il vérifie les limites des nœuds et des arcs, les directions du fichier `.cdf`, les pressions aux ports même fermés, les commandes, les débits nominés et le bilan de chaque nœud sur l’état complété. Cinq altérations sur copies doivent être refusées.

**Nature de la preuve.** Les XML [GasLib](https://gaslib.zib.de/data.html) et le [schéma des ouvrages](https://gaslib.zib.de/schema/Gas.xsd) donnent les entrées et les contraintes. Le contrôle Python est indépendant pour les bilans et les bornes. La loi de quantité de mouvement des conduites reste celle du moteur lors des deux calculs. Le point démontre une faisabilité stationnaire sous ces hypothèses. Il ne valide ni une trajectoire mesurée, ni une configuration en compression, ni un optimum économique. Le critère de choix interne d’une station active reste distinct. Crédit demandé par les auteurs du corpus, Pfetsch et al. (2012), [Validation of Nominations in Gas Network Optimization](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf), ZIB-Report 12-41, licence [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).

### Reproduction du point

Après la compilation de `nominated_study` décrite plus bas, depuis la racine du dépôt. Le dernier fichier contient les deux champs complets et la liste explicite des nœuds calculés analytiquement. Conserver les rapports hors du dépôt.

```sh
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
  "$c07/cold-3104.json" --published-only --fixed-controls > "$out/cold-3104.json"
python3 "$c07/check-582.py" "$out/cold-3104.json" back/dat --full-state "$out/state.json"
```

Empreintes SHA-256 de la nomination, du réseau converti, des conditions du rejeu et de l’état complété sur cette exécution. Le script contrôle aussi les empreintes des trois fichiers réseau indiquées plus haut.

```text
73d1239cc789792e2f739667647d15a0c687c17a508977b1664b46cb45a9e1d6  nomination_cold_3104.scn
98763f0518c1b1f1d666df548c9b41f52e63910a04ca36db85f23b84ef24b322  network_sha256
f3a9c84276e1bac1ec85e4925b50721d8b2cfac4b5ded06a23a5ec276012f16c  boundaries_sha256
ec6f1e2d5740d4038874ab0c8adb586247627b8c719822a861a0ea1895c0d553  state.json
```

## Exécution et licences

Le service Rust sans classement mixte n’a besoin d’aucun paquet Python ni accès réseau. L’exemple `c07_ranked_choices` accepte le chemin d’un adaptateur local choisi par l’opérateur. Il utilise `python3` et le `timeout` GNU avec une limite de trois secondes par appel. Le processus et son environnement relèvent de l’opérateur. Le service Rust ne lance aucun processus et ne prend aucun chemin d’exécutable dans une étude.

Le banc a utilisé SciPy 1.17.1, NumPy 2.4.3 et HiGHS 1.12.0. HiGHS utilise MIT et SciPy BSD 3 clauses. Les conditions de redistribution portent notamment sur la conservation des avis. Les roues installées incluent leurs propres avis pour les bibliothèques liées. GazFlow ne distribue pas ces roues. Le chemin non linéaire optionnel a utilisé l’IPOPT Debian 3.11.9, dont le paquet indique notamment CPL 1.0. [HiGHS](https://github.com/ERGO-Code/HiGHS/blob/v1.12.0/LICENSE.txt) · [SciPy](https://github.com/scipy/scipy/blob/v1.17.1/LICENSE.txt) · [NumPy](https://github.com/numpy/numpy/blob/v2.4.3/LICENSE.txt) · [Paquet IPOPT](https://metadata.ftp-master.debian.org/changelogs/main/c/coinor-ipopt/coinor-ipopt_3.11.9-2.3_copyright)

## Reproduction

Avec l’image de développement du dépôt et les données publiques locales attendues par les [recettes](../README.md), compiler et exécuter les tests.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-study --no-default-features --test ranked_choices
docker compose run --rm --no-deps -T back cargo test --locked --offline \
  -p gazflow-study --features nlp-ipopt --test ranked_choices
docker compose run --rm --no-deps -T back cargo build --locked --offline \
  -p gazflow-study --no-default-features --example c07_ranked_choices
docker compose run --rm --no-deps -T back cargo build --locked --offline \
  -p gazflow-io --features nlp-ipopt --example nominated_study
```

Dans un environnement Linux avec les binaires compilés, Python 3.12 et GNU `timeout`, depuis la racine du dépôt. Le premier appel utilise le Python local muni des deux bibliothèques indiquées plus haut. Le dernier appel de l’exemple choisit un `PATH` où `python3` est sans SciPy et NumPy, à adapter à l’installation locale. Le script de vérification utilise uniquement la bibliothèque standard.

```sh
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
runner=back/target/debug/examples/c07_ranked_choices
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 \
  "$runner" scripts/nova/rank-c07.py > "$out/mixed.json"
"$runner" > "$out/reference.json"
PATH=/usr/bin:/bin "$runner" scripts/nova/rank-c07.py > "$out/unavailable.json"
for case in gaslib11-jour gaslib11-pointe gaslib40; do
  docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
    "docs/science/validation/nominations/$case.json" > "$out/$case.json"
done
docker compose run --rm --no-deps -T -w /app back back/target/debug/examples/nominated_study \
  docs/science/validation/nominations/gaslib582.json --published-only > "$out/gaslib582.json"
python3 "$c07/check.py" "$out" --journal "$out/mild-618-journal.csv"
```

Pour rejouer `cold_13`, copier la recette `gaslib582.json` dans le même répertoire et remplacer uniquement le nom `nomination_mild_618.scn` par `nomination_cold_13.scn`. Pour `warm_95_2051`, utiliser le chemin `back/dat/Nominations-582_95-v2-20211129/nomination_warm_95_2051.scn`. Le drapeau `--published-only` s’applique aux deux essais.
