# R12 D03 · Secours causal en cas de perte de mesures

Le [registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages) demande une prévision chronologique sans utilisation des cibles. Cet essai prévoit la consommation agrégée du créneau d’une heure qui débute à l’émission. Il compare le secours aux trois références D03 et au [repli par sélection en ligne](prevoir42.md#repli-par-sélection-en-ligne-sur-une-seconde-réserve). Les volumes horaires sont exprimés en MWh PCS à 0 °C.

## Protocole gelé

Le [plan de campagne](../../scripts/forecast-d03/prevoir45/plan.json) fixe la chronologie, les pertes et les empreintes des trois exports avant le premier calcul sur la réserve. La campagne utilise les lignes définitives de [distribution nationale](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [distribution régionale](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) et [centrales NaTran](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). Pour le fichier régional, elle reprend la projection archivée sur les seules régions et les seuls opérateurs des sept séries du protocole précédent. Les exclusions du lecteur D03 restent en vigueur.

- L’amorce débute en septembre 2021. La meilleure référence fixe se choisit sur novembre et décembre 2021, parmi persistance, même heure civile la veille et même heure civile la semaine précédente. Seules comptent les cibles reçues au premier minuit de janvier à Paris. Les références couvrant au moins 95 % de ces cibles se comparent sur leurs cibles communes. Le seuil de pointe propre à chaque série est le 95e centile des mesures de 2021 reçues à cette même coupure.
- La réserve couvre les 1 416 heures de janvier et février 2022. Les deux jours atypiques prévus sont les 1er et 2 janvier, lors du week-end du Nouvel An. Cette réserve est distincte des périodes évaluées lors des deux campagnes précédentes. Les mêmes agrégats sont utilisés et les séries nationales et régionales se recouvrent.
- Deux régimes simulent une réception deux heures après le début du créneau ou 24 h après la fin de la ligne publique. Chacun est rejoué avec et sans deux suppressions permanentes, de 12 h à partir du 12 janvier à 04 h UTC et de 72 h à partir du 9 février à 04 h UTC. Les cibles des créneaux masqués restent évaluables. Les 48 h après chaque perte sont publiées.
- Les critères par série et scénario sont ceux de [D03-42](../../scripts/forecast-d03/prevoir42/plan.json). Il faut 95 % de cibles sur la grille et 95 % de paires avec la référence parmi ces cibles, au moins 20 paires en pointe, une erreur absolue moyenne totale strictement inférieure, aucune hausse en pointe, les jours atypiques ou pendant les pertes, et au moins 85 % de couverture avec un intervalle sur au moins 95 % des cibles. Les verdicts utilisent les valeurs avant arrondi.

## Modèle de secours

Le secours examine les 42 derniers jours à la même heure civile. Il privilégie le même type de jour, puis les jours non ouvrés pour un week-end ou un jour férié fixe, avec au moins trois analogues. Le moteur D03 écarte les heures civiles répétées comme ancres saisonnières. Pour chaque donneur retenu, il compare jusqu’aux huit dernières observations reçues à leurs équivalents chez le donneur, obtenus par le décalage horaire UTC entre le donneur et l’émission. Si au moins quatre écarts sont disponibles, leur médiane corrige le niveau du donneur. Les observations récentes couvrent au plus 24 h. La correction est atténuée à mesure que la dernière observation vieillit. La médiane des prévisions d’au plus douze donneurs fournit l’analogue. Avec une mesure âgée de quatre heures au plus, une seconde proposition ajoute à cette mesure la médiane des pentes analogues sur le même pas de temps.

Le modèle combine ces propositions et les références disponibles selon leur erreur absolue sur les sept derniers jours. Les erreurs proviennent des prévisions déjà émises dont la cible est parvenue, pour des âges de dernière mesure comparables (au plus 4 h, 5 à 24 h, 25 à 48 h, 49 h à sept jours). La combinaison exige au moins 48 erreurs communes aux propositions disponibles et donne un poids relatif égal à la quatrième puissance du rapport de la meilleure erreur à l’erreur de la méthode. En dessous de 48 erreurs, le choix privilégie la persistance en réception fraîche et l’analogue ensuite. Après 48 h, la persistance sort de la combinaison si une autre proposition reste disponible. Après sept jours sans mesure, le modèle s’abstient.

L’intervalle empirique de niveau nominal 90 % utilise les erreurs absolues déjà reçues du secours émis, sur 28 jours et avec au moins 48 valeurs. Il privilégie les résidus correspondant à l’âge courant. À défaut, il réunit les résidus de tous les groupes et élargit le rayon au-delà de 48 h d’âge selon la racine du rapport entre l’âge et 48 h. Le bord inférieur est ramené à zéro si nécessaire. Les bornes, la dernière réception utilisée pour le point et la dernière réception de calage sont journalisées.

Les essais de mutation et de retrait modifient ou suppriment toutes les mesures reçues après la coupure du 25 janvier. Ils comparent les points, les bornes, les réceptions utilisées et les modes jusqu’à cette coupure dans les quatre scénarios. Le lecteur de preuve vérifie ensuite chaque cible, réception et émission du journal et recalcule les erreurs appariées ainsi que les couvertures.

## Résultats

**Le secours passe 12 cas sur 28 et échoue au critère global.** Le repli précédent en passe 7 sur la même grille et avec les mêmes seuils. Le nouveau secours réduit la MAE totale face à la référence fixe dans les 28 cas, de 6,8 à 68,8 % sur les paires disponibles. Il réduit aussi la MAE totale du repli précédent dans 27 cas sur 28. Les deux modèles donnent un point pour chacune des 39 648 émissions. La couverture globale du nouveau secours s’étend de 85,2 à 93,6 % selon le cas.

**Pendant les 84 heures de perte, la MAE diminue face au repli précédent sur dix des quatorze cas et face à la référence fixe sur cinq des quatorze cas.** L’Île-de-France et la Bretagne en réception horaire sont les deux seuls cas avec pertes qui franchissent tous les seuils, contre quatre pour le repli précédent. Le tableau compare les erreurs sur les 84 cibles communes aux deux modèles de secours, en MWh PCS par créneau d’une heure.

| Série | Horaire, repli 42 → nouveau | Différée, repli 42 → nouveau |
| --- | ---: | ---: |
| Distribution NaTran | 5 424,7 → 4 126,0 | 7 011,2 → 5 452,4 |
| Distribution Teréga | 725,5 → 750,4 | 1 066,6 → 924,3 |
| Île-de-France | 1 585,1 → 1 112,6 | 1 434,1 → 1 388,2 |
| Occitanie | 453,0 → 532,1 | 497,7 → 600,4 |
| Bretagne | 324,1 → 164,5 | 220,9 → 170,8 |
| Grand Est | 909,8 → 577,4 | 701,7 → 853,1 |
| Centrales NaTran | 1 991,8 → 897,2 | 1 387,2 → 1 341,3 |

Pendant les pertes, la MAE du secours excède celle de la référence sur neuf cas. Par exemple, la distribution NaTran en réception différée passe de 4 130,6 à 5 452,4 MWh face au profil de la semaine précédente. La MAE horaire pendant les pertes de l’Île-de-France baisse de 2 495,8 à 1 112,6 MWh face à la persistance. Dans les scénarios avec suppressions, le créneau de la veille ou de la semaine précédente peut correspondre à une mesure perdue. L’indisponibilité de la référence plafonne le support à 1 332 paires sur 1 416 dans huit cas, soit 94,1 %, sous le minimum de 95 %. Les jours atypiques entraînent huit refus et les pointes deux. Ces motifs se recoupent.

Les 28 témoins de causalité conservent leurs 745 émissions comparées chacun. Selon le cas, de 8 065 à 8 184 mesures tardives ont été mutées ou retirées. La relecture du journal vérifie 39 648 émissions et recalcule 238 922 paires en comptant les méthodes et les cohortes qui se recouvrent. Sous le quota de deux CPU, le 95e centile du calcul du point et de l’intervalle du secours est compris entre 0,174 et 0,303 ms selon le cas. Le maximum relevé est de 11,84 ms.

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel | `9692d885f2346bcab5a9f827bec8c8962c3ed3e9b953e6090ed901af27f4a1c4` |
| Journal compressé | `f2365e4270139ecfd7ae7c67c9f5746f66d707e1270f064b502fd86a7b19dfcb` |
| Scores de la première campagne | `402d1d44670d10e96f15649f539d3131c8ebd07aaba95231a640598b61bbd866` |

![Évolution de l’erreur pendant les interruptions](../assets/prevision-index.svg)

Le [bilan des 28 cas](../../scripts/forecast-d03/prevoir45/bilan.json)
conserve les motifs de refus et les moyennes avant et après modification.
La comparaison porte sur les mêmes cibles. Elle distingue les 1 416 heures
de réserve des 84 heures en panne.

## Reproduction

Utiliser Python 3.11 ou supérieur et les données de fuseaux IANA. Les trois archives de 2021 et 2022 et la projection régionale se reconstruisent selon la [recette précédente](prevoir42.md#résultats-de-décembre-2022). Les trois empreintes de la projection sont fixées dans `plan.json`. Depuis la racine du dépôt, définir `SOURCES` avec le chemin absolu de la projection et `SORTIE` avec le chemin absolu d’un répertoire neuf. Exécuter avec le [budget CPU partagé](cpu-budget.md). Lors de la campagne, la portée systemd a appliqué un quota vérifié de deux CPU sans affinité imposée.

```sh
set -eu
S=scripts/forecast-d03/prevoir45
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli45.py" evaluate "$SOURCES" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli45.py" audit "$SOURCES" "$SORTIE"
python3 -B "$S/bilan.py" "$SORTIE/scores.json" > "$SORTIE/comparaison.svg"
cmp docs/assets/prevision-index.svg "$SORTIE/comparaison.svg"
```

Le code `1` indique un refus scientifique et conserve le journal et les scores. Le code `2` indique une erreur de contrat ou de lecture. Les temps de calcul varient d’un rejeu à l’autre. Ils séparent le calcul du secours, celui de l’ancien repli et les références, tandis que l’ingestion est chronométrée pour l’ensemble des méthodes.

La commande expérimentale accepte le même CSV unitaire que D03-42. Le niveau et les bornes sont dans le champ `secours` avec leur provenance temporelle.

```sh
python3 -B scripts/forecast-d03/prevoir45/cli45.py predict mesures.csv \
  --issue 2022-01-12T10:00:00Z
```

Les horodatages des réceptions sont simulés sur des consommations publiques définitives. La portée de validation se limite à l’horizon d’une heure et aux consommations agrégées.
