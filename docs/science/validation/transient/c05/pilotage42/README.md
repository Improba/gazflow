# R08 · Pilotage anticipé des apports sur GasLib-4197 modifié

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Sur le réseau **modifié**, le pilotage passe les 24 h avec **0 fin de pas hors pression d’étude sur 325**. La référence en comptait 212 sur 302. Le stock termine à **+2,102 kg** du départ, contre +316 224 kg. Le bilan interne final vaut +8,118 × 10⁻⁸ kg. Les 38 plafonds de pression d’origine et la borne basse du régulateur 1 restent enfreints à chacune des 325 fins de pas.

| Journée complète | Pas acceptés / rejets | Fins de pas hors pression d’étude | Défaut interne final (kg) | Variation de stock à 24 h (kg) | Intégration (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Référence](../echelle40/resultats.json) | 302 / 10 | 212 | +7,514 × 10⁻⁸ | +316 224,429 | 263,06 |
| A · Compensation à l’est | 386 / 62 | 178 | +1,417 × 10⁻⁷ | +178 598,847 | 619,66 |
| B · Apport à l’ouest et pression pilotée | 325 / 20 | 0 | +7,072 × 10⁻⁸ | −46 546,915 | 356,53 |
| Pilotage avec correction à 24 h | 325 / 20 | 0 | +8,118 × 10⁻⁸ | +2,102 | 409,59 |

![Comparaison des stocks et des pressions sur la journée](comparaison.svg)

[Résultats des quatre calculs](resultats.json) · [Observations du rejeu continu](journee.json)

Ces quatre mesures et le rejeu de performance précèdent la correction de la
sommation du stock. Pour retrouver les anciennes valeurs exactes du pilotage
final, utiliser la révision `0f47d54`. La section [Stock publié](#stock-publié)
donne les contrôles à exécuter sur la version actuelle.

## Périmètre du calcul

On reprend le [point de départ d’échelle 40](../echelle40/README.md) sur les 4 197 nœuds, 4 466 liaisons et 4 292 cellules, avec la nomination `hot_2476`. Le profil C05 des soutirages reste identique, modulé à ±10 % avec interpolation linéaire entre les valeurs horaires. Les 32 sorties injectantes gardent leurs débits. Le gaz, les conditions initiales, les régulateurs et les stations sont inchangés. Le solveur utilise toujours TR-BDF2 avec des pas de 300 s au plus et une réduction à 256 parcelles par conduite.

Les seules nouvelles commandes sont des écarts aux apports initiaux des sources 1, 2, 7 et 10 en kg/s et à la pression initiale de la source 11 en Pa. Les quatre débits valent au départ 33,5993, 31,4761, 4,5944 et 0 kg/s. La pression de la source 11 vaut initialement 56,01325 bar absolus. Le débit de cette source résulte du calcul. Chaque fichier de commande contient 24 lignes horaires de 1 à 24 h. Les écarts valent zéro à 0 h. Ils s’interpolent linéairement entre deux échéances. Ces profils expérimentaux changent les nominations d’entrée.

## Limites d’origine et seuils

Le [manifeste des limites](../echelle40/bornes.json) reste identique. Au départ, 38 plafonds de pression publiés et le minimum de débit du régulateur 1 sont enfreints. Les décisions et sens observés s’écartent du premier choix CDF dans 85 groupes sur 413. Le cas strict reste exclu pour cette nomination. Le contrôle des [coupures et des nominations](../echelle40/README.md#lecture-stricte-des-données) reste applicable.

Le verdict transitoire reprend le [lecteur C05](../echelle40/audit.py). Le calcul doit atteindre 86 400 s et les 24 échéances horaires, avec un défaut de bilan interne final de valeur absolue au plus égale à 10⁻⁷ kg. Le contrôle des pressions utilise la tolérance de 1 Pa sur les bornes nodales et plafonds de conduite à chaque fin de pas acceptée. On suit séparément la variation de stock physique, sans modifier le critère de bilan. Pour le débit signé du régulateur 1, la tolérance de comparaison est de 10⁻⁸ kg/s.

## Recherche des consignes

Le [premier essai](commandes-a.json) répartit la variation prévue des soutirages, de crête 41,546 kg/s à la densité initiale, au prorata des trois débits positifs imposés. La pression de la source 11 reste fixe. Le déficit maximal de stock passe de 556,249 t à 267,125 t. Mais deux zones ont des besoins opposés. À 7 h, la pression dépasse le plafond d’étude d’environ 0,491 bar à `sink_677` et descend sous le minimum de 0,339 bar à `sink_309`. Le bilan interne final de +1,4174 × 10⁻⁷ kg dépasse aussi la tolérance. Ce réglage est refusé.

Le [deuxième essai](commandes-b.json) cible la zone ouest en mobilisant la source 10, inactive au départ. La source 11 sert à contenir la remontée des pressions de l’après-midi. Les sources 1, 2 et 7 gardent leurs débits de départ. Le [calcul de présélection](prevoir.py) emploie trois réponses autour du point initial, au profil de soutirage et à deux impulsions horaires unitaires sur les sources 10 et 11. Il fige les modes des ouvrages, répartit le stockage de chaque conduite par moitié à ses extrémités, approche la pente de la perte de charge par un exposant de 1,96 et majore la capacité massique du gaz de 12 % à 50 bar avec une correction proportionnelle à la pression. Les coefficients sont des hypothèses de recherche.

Le programme linéaire pénalise l’amplitude et les différences secondes des commandes. Il vise une marge indicative de 0,20 bar après trois heures sur onze sorties proches d’une limite et anticipe un déficit de 20 t à l’échéance sur ce modèle simplifié. On majore ensuite de 14 % l’apport proposé à l’ouest pour tenir compte des écarts entre le calcul simplifié et l’essai A autour du minimum de pression. La consigne de pression est relevée de 5 200, 10 400 et 15 600 Pa aux trois dernières échéances pour réduire le déficit prévu. Les seuils de l’audit hydraulique restent inchangés. Cette présélection ne démontre ni l’optimalité ni la faisabilité.

Le débit de la source 10 atteint 23,318 kg/s à 6 h puis revient à zéro à 14 h. Son activation et les consignes horaires de la source 11 supposent des disponibilités qui ne sont pas établies pour ces ouvrages. Les résultats décrivent un scénario d’étude ajusté sur une journée connue. Lors de cette campagne, les décisions de régulation, l’amorce et les limites ajustées n’avaient pas été testées sur une nomination réservée. Le [contrôle ultérieur sur trois nominations](../nomination50/README.md) montre que chaque transfert nécessite un nouveau contrôle de faisabilité.

## Réglage du stock à 24 h

L’essai B termine sous les bornes d’étude, avec un déficit final de 46,547 t. Pour ajuster la dernière consigne, on repart cinq fois de l’état accepté à 23 h. On cherche la variation de pression de la source 11 à 24 h qui annule la différence entre le stock calculé et les 34 323 546,344569 kg du départ. Le premier essai relève la consigne de 10 000 Pa. La méthode de la sécante utilise ensuite les deux derniers écarts de stock. La recherche s’arrête à moins de 10⁻⁴ kg ou après six essais. Elle s’interrompt aussi en cas de refus, de pente nulle ou de correction proposée supérieure à 3 bar en valeur absolue. Ces critères servent uniquement à choisir une commande.

Les cinq reprises durent au total 128,99 s. La dernière propose +34 640,587679 Pa par rapport à la consigne terminale B. La [fiche retenue](commandes.json) conserve exactement les 23 premières consignes et les débits de B. Sa pression terminale à la source 11 vaut 55,956916 bar absolus. La pression de départ et les compositions ne sont pas imposées à l’arrivée. Restituer la masse totale ne garantit donc pas un régime cyclique.

## Rejeu continu et écarts résiduels

Le rejeu continu retrouve exactement les 312 observations de B jusqu’à 23 h. Il termine **2,102076 kg** au-dessus du stock initial, soit 6,12 × 10⁻⁸ du stock de départ. La dernière reprise isolée estimait un déficit de 0,000006 kg. La différence est vraisemblablement liée aux pas d’intégration. Le tir redémarre avec un pas proposé de 300 s, sans durée antérieure. Le [contrôleur de pas](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs) du rejeu garde la durée précédente de 114,891 s et borne la croissance au facteur deux. Le pas suivant 23 h y dure effectivement 229,782 s. La dernière heure comporte 13 pas acceptés. On n’a pas isolé la part de chaque effet de reprise. Les 2,102 kg mesurés sur la journée complète font foi.

Le stock descend de 169,965 t à 38 100 s et dépasse le stock initial de 13,834 t à 67 448,15 s. Le débit du régulateur 1 demeure entre −0,027112 et −0,020804 kg/s, dans les limites d’étude et sous son minimum publié de zéro. La pression de la sortie 309 descend à environ 50,284 bar absolus pour un minimum de 50,01325 bar. La sortie 677 atteint 52,9962 bar pour un plafond d’étude de 53 bar. Ces contrôles s’appliquent aux fins de pas acceptées. Ils ne couvrent pas les états intermédiaires, toutes les limites de débit ni le service individuel en transitoire.

Le plus grand défaut de bilan interne d’un pas vaut 8,37 × 10⁻⁹ kg. La reconstruction à partir du stock publié, du stock initial et des échanges cumulés donne un écart final de **−1,360 × 10⁻⁷ kg**. Elle dépasse 10⁻⁷ kg en valeur absolue à 77 fins de pas, avec un maximum de 2,199 × 10⁻⁷ kg à 28 200 s. Comme pour la référence, la comparaison au seuil C05 porte sur le cumul interne final. La reconstruction sur les valeurs publiées dépasse cette valeur même à l’échéance.

La [somme des défauts de pas](../../../../../../back/crates/gazflow-core/src/transient/study.rs) utilise les variations de masse calculées à chaque pas et les échanges du même pas. La somme compensée des 325 défauts publiés redonne +8,117542266 × 10⁻⁸ kg. La seconde méthode soustrait deux stocks d’environ 34,3 millions de kg et le cumul des échanges. À cette échelle, deux valeurs binaires consécutives en double précision sont espacées d’environ 7,45 × 10⁻⁹ kg. Le défaut recomposé final représente environ 18 de ces intervalles. On ne peut donc pas l’expliquer par le seul arrondi final d’une valeur. La sommation compensée des trois totaux ne récupère pas l’information perdue pendant leur calcul. La trace confirme le critère interne mais ne permet pas de confirmer indépendamment la conservation à 10⁻⁷ kg avec les seuls totaux.

Le rejeu effectue 670 étages implicites. Le maximum de mémoire résidente du processus atteint 349 996 Kio, mesuré sur Linux par `VmHWM`. Les temps de la table sont des mesures isolées sous quota partagé de deux CPU, hors compilation, régime permanent et réglage. La variabilité de la charge interdit d’interpréter les écarts de temps comme un coût intrinsèque des commandes.

## Reproduction du calcul

Partir du [rejeu stationnaire](../echelle40/README.md#reproduction) et conserver les variables `DAT`, `OUT` et le fichier `$OUT/amorce-intermediaire.json`. Depuis la racine du dépôt, lancer les essais dans le conteneur backend sous quota. Les commandes publiées suffisent au rejeu. Le fichier des commandes au régime permanent et les bornes restent ceux de la référence.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  cargo test --locked -p gazflow-io --example echelle40
  cargo clippy --locked -p gazflow-io --example echelle40 --no-deps -- -D warnings
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  c=/app/docs/science/validation/transient/c05
  ref=$c/echelle40
  for variant in "-a" "-b" ""; do
    options=()
    if [ "$variant" = "-b" ]; then options=(ajuster); fi
    "$bin" "$ref/commandes.json" /preuve/amorce-intermediaire.json \
      "/preuve/pilotage$variant.json" "$ref/bornes.json" jour \
      "$c/pilotage42/commandes$variant.json" "${options[@]}"
  done
'
```

La commande sans argument après `jour` reste celle de la référence. L’option `ajuster` ajoute à la sortie du calcul complet des essais de la dernière heure. Aucun de ces essais ne remplace la trajectoire continue du fichier. Pour relire les sorties et vérifier le graphique, lancer les commandes suivantes.

```sh
p=docs/science/validation/transient/c05/pilotage42
for variant in "-a" "-b" ""; do
  python3 -B "$p/bilan.py" --stock-compense "$DAT" "$OUT/pilotage$variant.json" \
    "$p/commandes$variant.json" > "$OUT/bilan$variant.json"
done
python3 -B "$p/bilan.py" --stock-compense "$DAT" "$OUT/pilotage.json" "$p/commandes.json" --verdict
python3 -B -m unittest discover -s "$p" -v
python3 -B "$p/figure.py" > "$OUT/comparaison.svg"
cmp "$p/comparaison.svg" "$OUT/comparaison.svg"
```

Avec `--verdict`, le code 2 signale un refus pour couverture, bilan interne ou pression d’étude. Le verdict ne porte pas sur le retour exact du stock, ni sur la conformité aux données d’origine. Les [observations publiées](journee.json) reprennent toutes les fins de pas du pilotage sans la liste auxiliaire des quinze marges les plus proches.

Pour reconstruire aussi la présélection B, le script facultatif utilise NumPy 2.4.3 et SciPy 1.17.1. On a retrouvé les 24 commandes de la fiche en partant du rejeu stationnaire. SciPy transmet l’option de limitation à un thread au solveur HiGHS en émettant un avertissement.

```sh
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python3 -B "$p/prevoir.py" \
  "$DAT" "$OUT/rejeu.json" > "$OUT/proposition.json"
```

## Seconde mesure de la journée

Après la [réutilisation de la factorisation du mélange](../lu42/README.md),
le même pilotage a été rejoué sans modifier les commandes, les pas demandés,
les bornes ni le profil de compilation. L’intégration passe de **409,59 s à
356,91 s**. Sa durée diminue de 12,9 % sur cette paire. La mémoire résidente
maximale indiquée par le processus passe de 341,8 à 341,4 Mio. Ces deux
exécutions non alternées sur un poste partagé ne suffisent pas à attribuer
la variation de durée à l’optimisation seule.

Les 325 observations et le résultat stationnaire restent identiques après
lecture du JSON, y compris les classements des pressions les plus proches
des limites. La comparaison couvre toutes les sorties de l’exemple. Elle
ne donne pas accès à chaque état intermédiaire de Newton. Le
[comparateur](comparer_jour.py) trie les clés, neutralise les deux durées
et le pic mémoire, compare les résultats, puis vérifie l’empreinte du
[rejeu de contrôle](rejeu-lu.json). Pour contrôler la sortie de la révision
`0f47d54` sur le même environnement, lancer depuis la racine

```sh
python3 -B "$p/comparer_jour.py" "$OUT/pilotage.json"
```

## Stock publié

Un lecteur peut-il vérifier la conservation à partir des seules valeurs
exportées ? Sur le pilotage final, il retrouve désormais un défaut inférieur
à 10⁻⁷ kg à chacune des **325 fins de pas**. On conserve les 39 dérogations
aux limites du réseau d’origine. Ce résultat porte sur la comptabilité de
masse dans une simulation.

![Écarts avant et après correction de la somme des stocks](stocks.svg)

| Bilan en kg | Ancienne somme | Somme compensée |
| --- | ---: | ---: |
| Défaut externe à 24 h | −1,360 × 10⁻⁷ | +8,011 × 10⁻⁸ |
| Maximum absolu sur les fins de pas | 2,199 × 10⁻⁷ | 8,500 × 10⁻⁸ |
| Fins de pas au-dessus de 10⁻⁷ kg | 77 | 0 |
| Défaut interne à 24 h | +8,118 × 10⁻⁸ | +8,118 × 10⁻⁸ |

Les petites erreurs d’addition s’accumulaient dans les deux sommes de
4 292 masses. Le moteur applique maintenant la [sommation compensée](../../../../model/07-numerics.md)
au départ et à chaque pas. Le [contrôle](stocks.py) convertit les nombres
binaires lus du JSON en fractions exactes. Il soustrait au stock instantané
le stock de départ puis la masse nette entrée cumulée. Le contrôle porte
sur l’arithmétique des valeurs livrées. Les flux proviennent du même moteur.
Il n’y a ni mesure physique indépendante ni changement du seuil C05.

Le [fichier de contrôle](stocks.json) donne les 326 stocks, départ compris.
Le comparateur remplace ces seuls stocks par leurs anciennes valeurs et
exige de retrouver l’empreinte historique de toutes les autres sorties,
après neutralisation des deux durées et de la mémoire. Il vérifie ensuite
l’empreinte du rejeu corrigé. Les pressions, débits et bilans internes
enregistrés concordent. Les 24 h ont pris 252,94 s lors de ce passage
isolé à deux CPU sur poste partagé. La variation par rapport aux précédents
chronométrages ne permet pas de mesurer le coût de la sommation.

Sur la version actuelle, exécuter les commandes de reproduction avec
`--stock-compense` comme indiqué plus haut. Sans cette option, le lecteur
exige la valeur de départ historique. Une différence d’une seule unité
du dernier bit invalide le contrôle de départ dans la version choisie.
Compléter le contrôle de la journée par les commandes suivantes.

```sh
python3 -B "$p/stocks.py" "$OUT/pilotage.json"
python3 -B "$p/figure_stocks.py" > "$OUT/stocks.svg"
cmp "$p/stocks.svg" "$OUT/stocks.svg"
```
