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

Le [journal mild_618](mild-618-journal.csv) conserve les 76 paires `dG_1` et `dG_2`, leur verdict et leur motif. On relève 58 coupures de capacité de masse, 12 bilans de composantes, un défaut d’assemblage du NLP et cinq recherches locales sans point vérifié. La meilleure somme normalisée de violations de phase I valait 0,2108398062. Le cas `warm_95_2051` est une nomination officielle du corpus 95 %. `cold_13` conserve les 76 mêmes combinaisons, avec 61 coupures de masse, 12 bilans de composantes et trois recherches locales sans point vérifié. La [fiche MINLPLib du cas cold13](https://minlplib.org/gastrans582_cold13.html) porte sur un modèle GAMS et un encodage différents. La condition d’un point hydraulique GazFlow rejoué sur une nomination publiée de GasLib-582 reste ouverte.

Les essais GasLib-582 utilisent les fichiers publics de la livraison v2 du 29 novembre 2021, attribués à l’équipe GasLib. Les nominations indiquent une licence Creative Commons Attribution 3.0 Unported. Le journal contient uniquement des résultats dérivés. [GasLib](https://gaslib.zib.de/data.html) · [Publication de référence](https://doi.org/10.3390/data2040040) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

```text
f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3  GasLib-582-v2-20211129.net
cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df  GasLib-582-v2-20211129.cs
0f46c55da225dabf363b9faea9b481fff1b2d6deaac12672f7ea836722b3d9ca  GasLib-582-v2-20211129.cdf
112c24b95159cbbfd4619c294c04ecf5861022ff35d9d21f63908802937aeb9a  Nominations-582-v2-20211129/nomination_mild_618.scn
eb1598e852493e73772d0f99bb0e20879a387a2f3d7cd1c4ac6efb3326191e4d  Nominations-582-v2-20211129/nomination_cold_13.scn
438639e4165c0aaa1df71d8901a620467bc107918acb45180c1431b1515a4ac8  Nominations-582_95-v2-20211129/nomination_warm_95_2051.scn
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
