# Maintenir les preuves scientifiques

La [fiche du modèle](../README.md) décrit les équations et renvoie à leur
implantation. La [matrice](README.md) indique ce qui a été vérifié et dans
quelles limites. Pour retrouver un résultat, partir du rapport et du
protocole de sa ligne. Les plans conservent aussi des campagnes historiques.

La CI teste les [commutations du solveur](planning/newton50/README.md),
l’exemple Rust du [4197](transient/c05/nomination50/README.md) et les
quatre étapes de [reprise du journal](../../testing/reprise50/README.md)
dans un même conteneur. Pour démontrer le retrait du support primaire,
utiliser le lanceur à quatre conteneurs. Les contrôles Python du
[11](transient/b14/precision50/README.md), de la [planification](planning/replan50/README.md),
des [mélanges](hydrates-e08/melanges50/README.md) et des
[branches](transient/e06/branches50/README.md) vérifient les lectures et
les résultats archivés. Ils ne relancent pas toutes les simulations.
Après une modification du moteur, rejouer les cas concernés et contrôler
les empreintes, les refus et les modes avant de réviser les chiffres.

Le [contrôle continu](../../../scripts/ci.sh) compare les baisses de pression
du tube idéal aux [résultats enregistrés](transient/e06/tube49/mesures/README.md),
puis vérifie les quatre séries du navigateur et le [graphique des seize capteurs](transient/e06/tube49/figure.py).
Le [test de la paroi](transient/e06/tube49/paroi/test_paroi.py) réutilise les
résultats archivés. Pour changer le modèle physique, relancer les onze
calculs selon le [protocole Euler](transient/e06/tube49/paroi/README.md#reproduire).
Les tests rapides du [repli à 24 s](transient/regulation49/README.md)
et de la [replanification](planning/replan49/README.md) ne remplacent pas
les campagnes complètes décrites par ces dossiers. Le [contrôle des rapports](planning/replan49/test_rapports.py)
vérifie la continuité des stocks entre jours, les bilans cumulés et
les écarts de coût. Il exige que les réalisations de référence restent
identiques quand on modifie uniquement la prévision rétrospective.

Le [contrôle des durées](benchmarks/d14-full-networks/verifier_bilan.py) recalcule les médianes de GasLib-135 et du triangle, le 95e centile du triangle et les dépassements relevés aux deux passages GitHub. Il vérifie les chiffres affichés dans le README et le dossier scientifique, sans relancer les simulations ni les tâches distantes.

Le [plan sur données publiques](../../plans/parite-donnees-publiques.md) porte
le statut courant des 23 usages. La mention « témoin » désigne un parcours
reproductible, même sur banc ou avec refus. La mention « ouvert » signale
une fonction qui reste sans témoin complet. Le [contrôle](../../../scripts/check_science.py)
compare les identifiants et les familles au registre, puis recalcule la
couverture des quatre familles et le total publié dans les synthèses.
Les bilans datés restent historiques. Ce contrôle de cohérence ne juge
ni la validité physique des résultats ni l’aptitude au remplacement.

Dans [la suite Docker](../../../scripts/ci.sh), le contrôle de cuve relit les temps
de passage de la CLI et compare les verdicts de lecture graphique. La campagne
de surveillance vérifie les reçus de la version courante sur les 35 entrées
publiées. La reprise des archives GFS1 utilise des copies hors dépôt.
Les expériences ODRÉ complètes utilisent les exports publics séparés.
La CI exécute leurs tests unitaires hors ligne.

## Lors d’une modification

1. Identifier la formule, sa convention de signe, ses unités, sa plage et
   ses options. Vérifier les valeurs du noyau et les surcharges du scénario.
   Corriger la fiche correspondante et les [limites](../limitations.md)
   si le domaine change.
2. Relier la preuve au code testé, aux entrées, à la révision, aux seuils
   et à la commande de rejeu. Distinguer les données imposées au calcul,
   celles utilisées pour l’étalonnage et les valeurs réservées à la notation.
   Conserver les échecs et les exclusions.
3. Rejouer le test ciblé. Si la sortie change, expliquer l’écart avant de
   publier un rapport. Ne pas remplacer un résultat ancien par une mesure
   issue d’un autre scénario. Distinguer temps de simulation et durée du
   processus, nombre de fils, pas, maillage et sorties.
4. Mettre à jour la matrice et les liens vers la preuve. Pour une nouvelle
   donnée externe, documenter son origine et ses droits, puis vérifier
   l’empreinte au rejeu. Conserver les classeurs et données GasLib hors Git.

## Contrôles de chaque intégration

Depuis la racine du dépôt, avec Python 3.11 ou plus récent et l’image backend
du projet, les commandes suivantes contrôlent les documents sans télécharger
les jeux de données.

```bash
python3 -B scripts/check_science.py
python3 -B scripts/test_check_science.py
python3 -B -m unittest discover -s scripts/forecast-d03
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core --test foundations
```

* Le [test Rust](../../../back/crates/gazflow-core/tests/foundations.rs)
  désérialise l’exemple des [conventions](../model/00-conventions.md),
  valide ses valeurs et compare toutes les clés au JSON produit par le
  noyau. Il vérifie également l’estimateur omis à sa valeur par défaut.
* Le [contrôle Python](../../../scripts/check_science.py) vérifie les
  liens Markdown locaux en ligne et les ancres de titres dans les fiches
  scientifiques, les pages d’accueil du projet et des tests, le
  [démarrage](../../quickstart.md), les [parcours](../../parcours.md),
  les [illustrations](../../assets/README.md), la [recette multimailles](../../testing/estimation-d02-multiloop.md), le [plan de transport](../../testing/transport-plan-c10.md),
  les [audits du 4 197](../../../scripts/r08-4197/structural.md) et le [plan des usages](../../plans/plan-implementation-simone.md).
  Il compare les tableaux délimités du [triangle](transient/osiadacz_triangle/simone.md),
  de [TransHyDE](transhyde/README.md), de [l’azote](transient/e06/detente/gaz_reel.md),
  des [passages et bilans](transient/e06/detente/trajet/README.md), de
  l’[effet de paroi](transient/e06/detente/paroi/README.md), du
  [débit masqué EnG2S](series/eng2s-d02/README.md), de la
  [rosée](hydrates-e08/rosee/README.md), de [Bukacek](hydrates-e08/rosee/bukacek/README.md), de la [précision GERG](cases/gerg-nist-grid/README.md),
  des [cinq tirages de pression](../../testing/observation-prevision-r12.md),
  des [décharges de cuve](transient/e06/cuve/README.md),
  du [tirage à deux boucles](series/d02-dynamic/README.md),
  des [48 essais de réplication](transient/replication/README.md),
  des [grilles du 11](transient/b14/maillage11.md), du [coefficient de Joule-Thomson](h2-binary-thermophysics/detente-h2/README.md),
  des [bilans du 582](nominations/c12-day582/README.md) et de la
  [valorisation des journées](nominations/c12-day582/cout.md)
  à leurs rapports versionnés. Le [contrôle des mesures](benchmarks/d14-full-networks/verifier_mesures.py)
  recalcule les statistiques du 135 et du 582 à partir des relevés.
* Le [tableau ODRÉ](../../testing/forecast-d03/variation-odre.md) reprend
  les erreurs des dix comparaisons horaires du [rapport](../../testing/forecast-d03/variation-odre.json).
  Le contrôle vérifie les effectifs et les valeurs reportées. La vérification
  des cibles et des heures de réception nécessite les exports d’origine.
* Le [contrôle de raffinement](transient/b13/pointes/test_raffinement.py)
  recalcule les écarts aux maxima archivés, les rapports d’ordre et les
  décisions temporelles. Le [graphique de débit](../../assets/raffinement-debit.svg)
  emploie les deux grilles de cette comparaison. La recherche indépendante
  des maxima exige les trajectoires complètes du [rejeu](transient/b13/pointes/raffinement.md).
* La figure de [stock horaire](../../assets/stock-horaire.svg) reprend les 49 valeurs
  du [relevé de la pointe de 1 %](transient/b13/pointes/mesures.json) entre 21 h et 22 h.
* Le [générateur SVG](../../../scripts/science_figures.py) recalcule les
  graphiques de [détente](../../assets/detente-sonique.svg) à partir des
  [erreurs de sortie et de passage](transient/e06/detente/amorcage/raffinement-heos.json),
  de [décharge](../../assets/decharge-cuves.svg),
  de [durée](../../assets/temps-gaslib135.svg), de
  [mesures masquées](../../assets/mesures-masquees.svg) et de
  [précision de lecture](../../assets/triangle-simone.svg) à partir des
  [relevés de cuves](transient/e06/cuve/comparaison.json), des [mesures D14](benchmarks/d14-full-networks/reemploi.json), du
  [rapport D02](series/d02-dynamic/coupled-result.json) et des
  [écarts du triangle](transient/osiadacz_triangle/comparison.json).
  Une différence avec les SVG versionnés fait échouer le contrôle.
  Vérifier manuellement les légendes, le texte alternatif et les captures
  selon les [indications de reproduction](../../assets/README.md).
* Après examen d’un nouveau rapport, `python3 -B scripts/check_science.py --write-tables`
  actualise les blocs entre marqueurs et les six graphiques. Relire le diff et
  les conclusions en prose, puis relancer le contrôle sans option.
* La [matrice des cas neutres](README.md#comparaisons-des-cas-neutres)
  dispose de son propre [profil de validation](../../../scripts/validation.sh).
  Les tableaux produits par ce profil restent sous son contrôle.

Ces vérifications ne relisent pas les pages web et ne prouvent pas la
justesse de toutes les équations. Les rejeux sur données externes et
l’examen du domaine physique restent distincts. Un test de cohérence
réussi ne change aucun verdict de qualification.
