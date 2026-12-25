# R08 · Changer la demande sur le réseau à 4 197 nœuds

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Le réglage de la journée initiale ne passe sur aucune des trois nouvelles
nominations.** La plus proche peut néanmoins être simulée sur 24 h après
une correction de pression. Le point de départ, la trajectoire, le stock
et le défaut de bilan répondent à quatre questions différentes.

[Sélection préalable](protocole.md) · [Données retenues](selection.json) ·
[Résultats au départ](resultats.json) · [Recherche de pression](pression.json)

## Le point de départ est-il admissible ?

Sur [GasLib-4197 v1](https://gaslib.zib.de/data.html), le
[témoin](../echelle40/README.md) utilise la nomination `hot_2476`. La
[sélection](selection.py) vérifie le manifeste des 2 859 fichiers de
nominations. Elle classe les 451 autres nominations chaudes dont les
débits diffèrent du témoin. La distance est la somme des écarts absolus
en volume normal aux entrées et sorties, divisée par la somme des valeurs
absolues du témoin. Les rangs 1, 226 et 451 sont choisis avant calcul des
pressions. Ces trois points ne donnent aucune fréquence de succès.

| Nomination | Distance | Débits modifiés | Limites d’origine enfreintes | Limites d’étude enfreintes | Diagnostic du départ |
|---|---:|---:|---:|---:|---|
| 2476 | 0 % | 0 | 39 | 0 | Référence |
| 1590 | 10,02 % | 746 | 39 | 6 | Surpression, jusqu’à 0,129 bar à la sortie 677 |
| 0685 | 55,65 % | 776 | 41 | 2 | Pression insuffisante de 11,41 bar aux sorties 298 et 704 |
| 2596 | 86,90 % | 790 | 43 | 19 | 15 plafonds et 4 débits de régulateur, en plus de l’écart à la source 11 |

Le [banc Rust](../../../../../../back/crates/gazflow-io/examples/echelle40.rs)
lit une autre nomination de la même archive avec `--nomination`. Si la
source qui injecte le plus change, il conserve la pression imposée à
la source 11 et rétablit le débit de l’autre source. L’[audit](audit50.py)
relit l’entrée XML et les champs hydrauliques. Sur 2596, le débit réel à la
source 11 s’écarte de la nomination de 1,11 × 10⁻⁹ kg/s en valeur absolue.
Le seuil est de 6,20 × 10⁻¹⁰ kg/s. Le contrôle de service s’arrête là.

Les essais gardent les 4 292 cellules, la loi de Papay, les
[consignes](../echelle40/commandes.json), la source 11 à 56,01325 bar
absolus et les [39 modifications de bornes](../echelle40/bornes.json).
Les décisions observées s’écartent du premier choix de 85 groupes du
fichier de décisions. Les [obstacles en lecture stricte](../echelle40/README.md#lecture-stricte-des-données)
restent applicables. Un résultat sous les limites d’étude ne vaut pas
respect du réseau publié.

## Pourquoi reprendre un calcul refusé ?

Avec la même amorce, les trois résolutions directes perdent une référence
de pression en cours de recherche. Les régulateurs indiqués sont les 72,
73 et 74 pour 1590, le 96 pour 0685 et le 31 pour 2596. Cela ne démontre
pas que le système d’équations est insoluble.

La [continuation](continuation.py) part de la solution du témoin. On fait
varier chaque débit de façon linéaire entre sa valeur de référence et sa
cible. Le premier incrément vaut 1/8. Après un succès, on double l’incrément
en utilisant les pressions et débits calculés comme amorce. Après un refus,
on revient au dernier état résolu et on divise par deux la distance à la
tentative refusée. La fraction est discrétisée en 1 024 unités avec arrêt
au bout de 22 tentatives ou si l’incrément s’annule. Le dernier fichier
doit être identique à l’original, et toutes les conditions de frontière
doivent retrouver celles de l’essai direct. Il faut 4, 17 et 4 résolutions
supplémentaires. Les états intermédiaires sont des amorces numériques,
sans signification temporelle ou contractuelle.

## Peut-on corriger le départ avec une seule consigne ?

L’[essai de pression](pression.py) est exploratoire et postérieur au
classement. Pour 0685, une hausse de 3 bar laisse les deux manques de
pression et crée 38 dépassements de plafonds. Une hausse de 6 ou 9 bar
supprime les deux manques en conservant les 38 dépassements. Ce sondage
ne prouve pas l’impossibilité d’une solution à d’autres réglages.

Pour 1590, la plus petite baisse essayée, 15 000 Pa, suffit. La source 11
passe à 55,86325 bar absolus. La marge de la sortie 677 sous son plafond
de 53 bar vaut 2 310 Pa au départ. La recherche porte sur des baisses de
15 à 50 kPa par pas de 2,5 kPa et un essai à 100 kPa. Les six refus de mélange
du moteur précédent sont conservés dans le fichier de résultats. Le
[traitement des boucles à entrée unique](../melange50/README.md)
permet de résoudre les 16 régimes avec le moteur corrigé. Les 15 premiers
respectent les limites d’étude. À −100 kPa, six pressions sont sous le
minimum, dont la sortie 309 à 49,73212 bar absolus. Cette sélection utilise déjà
les résultats du cas 1590.

![Pressions aux sorties 309 et 677 et variation du stock pendant la journée](pression.svg)

Le graphique montre un relevé par heure avec le programme de
[pilotage42](../pilotage42/commandes.json) inchangé à partir du nouveau
départ. La pression de la sortie 309 est rapportée à son minimum de
50,01325 bar absolus. Les contrôles portent sur les 320 fins de pas.
Les 38 plafonds d’origine et la limite basse de débit du régulateur 1
restent franchis à chacune de ces dates. Aucune fin de pas ne dépasse les
pressions d’étude. Le minimum entre deux pas n’est pas garanti.

Sous deux cœurs partagés, l’intégration TR-BDF2 a pris **180,5 s** hors
préparation. La variation de stock est de **−2 450,002 kg**. Le défaut de
bilan est la variation de stock moins l’apport net cumulé. La différence
recalculée en arithmétique rationnelle à partir des valeurs publiées vaut
+1,1745 × 10⁻⁷ kg, contre +1,1838 × 10⁻⁷ kg dans le bilan interne.
**La journée est refusée au seuil de 10⁻⁷ kg.** Le contrôle indépendant
franchit le seuil à sept fins de pas, dont la dernière.

## Précision et reconstitution du stock

Le [contrôle de précision](precision.py) conserve le même stationnaire, la
même demande, le même intégrateur et les mêmes commandes pour les deux
premières lignes. Le [réglage renforcé](../../../planning/newton50/README.md)
fixe les tolérances relative et de continuité à 2 × 10⁻¹³ et 10⁻¹⁴.
Il change également les instants de certains pas. Sur les 294 dates communes,
l’écart de stock atteint 8,59 kg. Les deux pressions suivies diffèrent au
plus de 15,17 Pa à la sortie 309 et de 6,61 Pa à la sortie 677.
Le changement de bilan ne peut pas être imputé au seul raffinement final.

| Rejeu continu | Pas acceptés / rejetés | Défaut interne à 24 h (kg) | Défaut recalculé à 24 h (kg) | Variation du stock à 24 h (kg) | Intégration (s) |
|---|---:|---:|---:|---:|---:|
| Service | 320 / 20 | 1,184 × 10⁻⁷ | 1,174 × 10⁻⁷ | −2 450,002 | 180,50 |
| Précision renforcée | 324 / 23 | −3,162 × 10⁻¹⁰ | 2,546 × 10⁻⁹ | −2 450,052 | 194,27 |
| Précision renforcée et dernière consigne modifiée | 324 / 23 | −1,008 × 10⁻⁹ | 8,313 × 10⁻¹⁰ | −1,401 × 10⁻⁶ | 185,35 |

**Seule la dernière ligne change la commande.** En partant de 23 h, quatre
essais de la sécante en 57,58 s proposent de relever de 1 870,37 Pa
la pression finale de la source 11. Le décalage par rapport à la pression
de départ à cette échéance devient -3763,04 Pa.
Le [rapport des deux rejeux renforcés](precision.json) contrôle chaque
échéance, le même état initial, les tolérances et le programme. Dans les
deux cas, les défauts recalculés restent sous 10⁻⁷ kg à chaque fin de pas,
les pressions d’étude sont respectées, les 39 écarts aux limites d’origine
persistent. Le temps par intégration exclut la recherche de consigne et
l’initialisation. La mise au point complète a demandé plusieurs simulations.

Le retour du stock concerne une masse totale simulée, sans garantie de
répartition spatiale, de contenu énergétique identique ni de reconduction
le lendemain. Les contrôles temporels portent sur les pressions aux
nœuds, les plafonds des conduites et la borne basse du régulateur 1.
Ils ne vérifient pas de nouveau toutes les autres contraintes techniques
du stationnaire à chaque instant.

Le [rejeu à échanges compensés](../../../planning/bilan52/README.md)
reprend la dernière ligne avec le même programme. Les trois lignes du
tableau ci-dessus restent celles de la version antérieure à cette modification.

## Reproduction du calcul

Lire le [protocole](protocole.md) et télécharger séparément
[GasLib-4197](https://gaslib.zib.de/data.html) et ses nominations dans
`back/dat`. Le jeu d’origine est monté sous `/archive` en lecture seule.
La continuation a besoin d’un répertoire de nominations **vide** dans le
conteneur pour essayer les débits intermédiaires. Le
[lanceur](rejouer.sh) vérifie que les dossiers sont vides et que le fichier
de départ reproduit l’empreinte de l’amorce intermédiaire. Les fichiers
dérivés et les journaux volumineux restent hors dépôt.

Depuis la racine du dépôt, préparer deux répertoires accessibles à
l’utilisateur du conteneur. Les résultats publiés utilisent deux fils
Rayon sous un plafond de deux CPU.

```bash
./scripts/fetch_gaslib.sh GasLib-4197
OUT=$(mktemp -d)
SCRATCH=$(mktemp -d)
docker compose run --rm --no-deps -T \
  -e RAYON_NUM_THREADS=2 -e CARGO_BUILD_JOBS=2 \
  -v "$PWD/back/dat:/archive:ro" -v "$OUT:/out" \
  -v "$SCRATCH:/app/back/dat/Nominations-4197-v1-20220119" back bash -ec '
  d=/app/docs/science/validation/transient/c05/nomination50
  cargo test --locked -p gazflow-io --example echelle40
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  bash "$d/rejouer.sh" "$bin" /out
  python3 -B "$d/pression.py" day /archive /out "$bin"
  python3 -B "$d/pression.py" report /archive /out > /out/rapport.json
'
```

Les deux étapes d’amorce reproduisent toutes les valeurs numériques
historiques. Le vecteur binaire trié des pressions et débits a pour
empreinte `f48c60dfdfed34512949fe86bdf11c1e5ed9322cf9c8d0c199568df87adbf957`.
Le JSON compact de l’amorce a une empreinte distincte du JSON avec espaces
de la première campagne. Le calcul à 55 bar relatifs peut afficher un
diagnostic interne de la factorisation creuse de faer. Le lanceur exige le
résultat et son empreinte avant de poursuivre.

Le fichier `pression.json` conserve le résultat historique avant correction
du mélange. Le [rejeu du mélange](../melange50/README.md#reproduction)
explique comment obtenir les deux exécutables et la sonde. Pour reproduire
les refus historiques, lancer aussi `rejouer.sh` avec le témoin historique
dans deux répertoires neufs. Conserver ce résultat séparé pour le
comparatif des deux versions. Le [rapport corrigé](../melange50/resultats.json)
couvre la grille de 1590. Les résultats hydrauliques des dix points déjà
résolus, dont le départ du calcul sur 24 h, restent identiques. La campagne
de précision utilise le moteur corrigé.

Le [contrôle rapide](test_nomination.py) ne demande ni fichiers GasLib ni
compilateur. Lancer `python3 -B -m unittest discover -s docs/science/validation/transient/c05/nomination50`
à la racine. Le [générateur SVG](figure.py) lit les relevés horaires
archivés. Il ne fait aucune interpolation hydraulique.

Pour vérifier le réglage de précision et la recherche du stock initial,
conserver les deux dossiers. Le programme à précision renforcée reprend le même
état stationnaire et les mêmes contrôles de pression. Le mode
`jour-strict` change uniquement les tolérances du transitoire.
L’option `ajuster` recherche un décalage sur la dernière heure par la méthode
de la sécante. Le calcul du dernier bloc d’une heure donne une proposition.
Seul le nouveau rejeu continu partant du début décide du bilan final.

```bash
docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=2 \
  -v "$OUT:/out" back bash -ec '
  p=/app/docs/science/validation/transient/c05
  d=$p/nomination50
  a=$p/echelle40
  bin=target/release/examples/echelle40
  "$bin" --nomination nomination_hot_1590.scn /out/1590_-15000.json \
      /out/seed1590.json /out/strict.json "$a/bornes.json" \
      jour-strict "$p/pilotage42/commandes.json" ajuster
  python3 -B "$d/precision.py" /out --proposal > /out/ajustement.json
  "$bin" --nomination nomination_hot_1590.scn /out/1590_-15000.json \
      /out/seed1590.json /out/adjusted.json "$a/bornes.json" \
      jour-strict /out/ajustement.json
  python3 -B "$d/precision.py" /out > /out/precision.json
'
```
