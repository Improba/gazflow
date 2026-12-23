# R12 D03 · Recalage sur la dernière journée de mesures reçues

La prévision porte sur la consommation agrégée du créneau d’une heure qui commence à l’émission, en MWh PCS à 0 °C. Cet essai compare un recalage sur les 24 dernières heures mesurées aux références D03 et aux secours précédents. Le candidat conserve la sortie de Prévoir 46 tant que la mesure a quatre heures d’âge au plus. [Registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages) · [D03](forecast-d03/README.md) · [Prévoir 46](prevoir46.md)

## Protocole gelé

Le [plan de campagne](../../scripts/forecast-d03/prevoir47/plan.json) fixe les dates, les paramètres, les seuils hérités de D03-42 et les empreintes des projections. Le gel comprend le code, les lecteurs, les références et les exports bruts de 2023 à 2025. Les valeurs sont définitives et les réceptions sont simulées comme lors des essais précédents. Les sept agrégats couvrent les deux opérateurs de transport au niveau national, quatre séries régionales et les centrales. Les distributions nationales et régionales se recouvrent. [Plan D03-42](../../scripts/forecast-d03/prevoir42/plan.json) · [Sources ODRÉ](forecast-d03/sources.json)

- L’amorce débute en septembre 2022. Novembre et décembre 2022 servent à sélectionner la référence fixe avant la coupure du 1er janvier 2023, à minuit à Paris. Ces mois recoupent la sélection ou la notation du repli D03-42. Seules comptent les cibles reçues à la coupure. Les références qui couvrent au moins 95 % de ces cibles se comparent sur leurs cibles communes. Le seuil de pointe est le 95e centile des mesures de 2022 reçues à la coupure, calculé par série et scénario. [Essai D03-42 de décembre 2022](prevoir42.md#résultats-de-décembre-2022)
- La réserve couvre les 2 159 créneaux UTC des mois civils de janvier à mars 2023 à Paris. Le passage à l’heure d’été retranche un créneau. Les 1er et 2 janvier forment la cohorte des jours atypiques. Ces mois sont distincts des fenêtres notées par les campagnes D03 sur ODRÉ. Ils proviennent de l’export 2023–2025 utilisé pour amorcer D03 et contrôler le calage des heures régionales en 2023. Les paramètres du candidat ont été fixés sans calcul de son erreur sur janvier à mars 2023. [Amorçage D03 et contrôle d’alignement](forecast-d03/README.md#jeux-et-protocole-figés)
- La réception est simulée deux heures après le début du créneau ou 24 h après la fin de la ligne publique. Chaque régime est rejoué avec et sans deux suppressions permanentes, de 12 h à partir du 18 janvier à 04 h UTC et de 72 h à partir du 15 mars à 04 h UTC. Les cibles des créneaux supprimés restent évaluables dans le journal. Les 48 h qui suivent chaque perte sont évaluées à part.
- Les critères par série et scénario reprennent D03-42. Ils exigent 95 % de cibles sur la grille et 95 % de paires avec la référence parmi ces cibles, au moins 20 paires en pointe, une erreur absolue moyenne (MAE) totale strictement inférieure, aucune hausse de MAE en pointe, les jours atypiques ou pendant les pertes, et au moins 85 % de couverture avec un intervalle sur au moins 95 % des cibles. Les verdicts utilisent les valeurs avant arrondi.

## Calcul causal

Pour une mesure âgée de plus de quatre heures et d’au plus sept jours, le candidat cherche jusqu’à 42 jours en arrière, à la même heure civile et pour le même type de jour. S’il trouve moins de trois donneurs éligibles pour un jour non ouvré, il recherche parmi l’ensemble des jours non ouvrés. Les catégories suivent le calendrier fixe utilisé par D03. Les heures civiles répétées restent exclues comme ancres saisonnières.

Pour chaque donneur, le recalage compare les 24 heures qui se terminent au dernier créneau observé avec les heures correspondantes décalées de l’écart entre l’émission et le donneur. Au moins douze paires doivent avoir été reçues. La médiane de leurs écarts, exprimée en MWh, est ajoutée à la valeur du donneur. Le poids de la correction vaut 1 à quatre heures d’âge et décroît ensuite avec une demi-vie de 72 h. Chaque estimation est bornée à zéro. Le point publié est la médiane des estimations issues des cinq donneurs éligibles les plus récents, ou de trois à quatre si le support est plus court. Prévoir 46 fournit la sortie quand le recalage manque de donneurs, pendant les quatre premières heures de fraîcheur et après expiration.

L’intervalle utilise le rayon empirique à 90 % des erreurs absolues déjà reçues dans le même groupe d’âge, sur les 28 derniers jours et avec au moins 48 erreurs. Les bornes des groupes sont 24, 48 et 168 h. Ces résidus proviennent des émissions ayant appliqué le recalage. Lorsque le rayon n’est pas calculable, l’intervalle publié est celui de Prévoir 46 étendu au point si nécessaire, lorsqu’un intervalle de Prévoir 46 existe. La borne basse reste positive ou nulle.

L’indicateur de mode dégradé reprend toutes les émissions dont la dernière mesure a plus de quatre heures, y compris les réceptions différées nominales. Le journal conserve aussi les émissions où le recalage s’active, les pertes et les reprises. Les comparaisons entre secours utilisent les cibles communes des quatre secours et conservent les intersections par méthode. Les témoins refont un préfixe de 45 jours jusqu’au 17 mars en modifiant et en retirant toutes les mesures reçues après la coupure. Ils comparent les points, les bornes, les réceptions utilisées et les modes. L’audit vérifie les empreintes, les cibles, leur réception, la fraîcheur, les conditions d’activation et les scores exportés.

## Résultats

**Le recalage réduit la MAE pendant les pertes dans 13 cas sur 14 face à Prévoir 46.** Les sept cas horaires progressent. En différé, le Grand Est est le seul cas en recul (+3,1 %). Les 84 cibles sont communes aux quatre secours dans chacun des 14 cas. Les gains sont compris entre 6,1 % et 67,3 % dans les cas en amélioration.

**La campagne refuse le remplacement global de Prévoir 46.** Le recalage respecte tous les critères dans 11 cas sur 28, contre 14 pour Prévoir 46, 15 pour Prévoir 45 et 7 pour le repli 42 sur la même réserve. Les verdicts portent sur les sept séries et les quatre scénarios. Ils incluent les pointes, les jours atypiques et le support commun avec la référence sélectionnée.

| Série | Réception | MAE Prévoir 46 | MAE Prévoir 47 |
| --- | --- | ---: | ---: |
| Distribution hors Teréga | Horaire | 8 868,0 | 4 411,5 |
| Distribution hors Teréga | Différée | 9 995,9 | 8 886,7 |
| Distribution Teréga | Horaire | 873,0 | 285,6 |
| Distribution Teréga | Différée | 902,1 | 559,0 |
| Île-de-France | Horaire | 2 342,3 | 1 073,3 |
| Île-de-France | Différée | 3 097,9 | 2 302,2 |
| Occitanie | Horaire | 406,1 | 181,2 |
| Occitanie | Différée | 425,6 | 395,5 |
| Bretagne | Horaire | 411,1 | 217,6 |
| Bretagne | Différée | 478,6 | 310,8 |
| Grand Est | Horaire | 827,9 | 771,2 |
| Grand Est | Différée | 1 253,0 | 1 291,2 |
| Centrales | Horaire | 2 380,9 | 1 650,2 |
| Centrales | Différée | 3 218,3 | 3 021,8 |

Sur les deux pertes considérées ensemble, le recalage améliore aussi la MAE de Prévoir 45 et du repli 42 dans 13 cas sur 14 pour chaque comparaison. Face à Prévoir 46, la MAE baisse dans les 14 cas pendant la perte de 12 h, dans 11 pendant la perte de 72 h et dans les 14 sur les 48 heures de reprise. Sur l’ensemble des 28 cas, la MAE baisse dans 14 face à Prévoir 46. Elle baisse en pointe dans 19 cas, reste égale dans 8 et augmente dans un. Pour les jours atypiques, elle baisse dans deux cas, reste égale dans 14 et augmente dans 12.

Le candidat émet un point sur chacun des 60 452 créneaux de réserve. Le changement d’heure enlève 23 cibles par cas. Chacune des 2 136 cibles restantes reçoit un intervalle. Leur couverture sur la réserve s’étend de 88,0 à 91,9 %. Pendant les pertes, la couverture par cas s’étend de 65,5 à 95,2 %, contre 65,5 à 92,9 % pour Prévoir 46. Le score de Winkler baisse dans sept des quatorze cas en perte. Les motifs de refus, qui se recoupent, sont les jours atypiques (14), le support apparié (3), les pointes (2), la MAE globale (2) et l’erreur en perte (1). Les trois refus de support apparié surviennent lorsque la veille a été retenue et que la réception horaire subit des suppressions. Dans ces cas, 2 028 des 2 136 cibles sont appariées, soit 94,94 %.

Les 28 témoins préenregistrés reproduisent les 1 081 émissions de leur préfixe, avec entre 307 et 378 mesures tardives mutées ou retirées. Le recalage est actif dans 21 témoins. Les sept témoins horaires sans suppressions s’arrêtent avant le changement d’heure. Un contrôle complémentaire au 28 mars confirme l’égalité de 1 080 émissions par série horaire sans suppressions, dont 21 activations du recalage, avec 97 mesures tardives mutées ou retirées dans chaque série. L’audit vérifie 101 444 émissions, sélection comprise, et recalcule les métriques sur 1 158 865 participations aux intersections avec recouvrements. Un second rejeu retrouve à l’identique les 3 623 émissions du cas horaire de distribution hors Teréga avec suppressions, sélection comprise. Le 95e centile du temps ajouté par le recalage va de 0,003 à 0,952 ms selon le cas, avec un maximum de 4,77 ms. Ces temps excluent le calcul de Prévoir 46, l’ingestion et la journalisation.

Une activation conditionnée par la réception est techniquement possible si la source a une cadence connue. L’émission peut constater qu’une réception utile manque à l’échéance prévue. Elle ne connaît les dates de perte de l’essai qu’après coup. En différé, le retard peut apparaître un jour après le début du trou, et un lot partiel peut masquer certains créneaux absents. Une rupture de cadence peut aussi signaler un changement d’heure ou un rejet par le lecteur. Les gains mesurés sur les dates de suppression ne suffisent donc pas à valider un déclenchement sélectif en exploitation.

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel | `6367c21822122d27b0029aca6e0fc17ea6b7279ba1b48298e5d1314f6464b978` |
| Journal compressé | `55699021a6887b00b7c82e96a1b7d1cba749f59bbbe3824330b57d4d15afdf19` |
| Scores | `d456fcc9bbd8be88bbfa47a0ad2b5754462fa849a409e165919d5a6cfbd6a6d8` |
| Audit du journal | `08ac20b8b1e2231256701dd743a76cfad170645038be98830bccbb0aee786eb9` |

## Reproduction

Utiliser Python 3.11 ou supérieur et les données de fuseaux IANA. Reconstituer la projection de 2021–2022 avec la [recette Prévoir 42](prevoir42.md#résultats-de-décembre-2022). Pour la projection de 2023–2025, utiliser les [exports bruts de D03](forecast-d03/README.md) et leur manifeste d’empreintes. Placer les trois lignes au format `empreinte  nom-du-fichier` dans `source.sha256` à côté des exports. Le projecteur régional garde les couples opérateur et région fixés dans D03-42. Le lecteur vérifie les totaux de chaque ligne conservée et exclut celles qui traversent un changement d’heure et dont les colonnes ne discriminent pas les décalages.

Depuis la racine du dépôt, définir `HISTO` avec le chemin absolu de la projection 2021–2022, `BRUT` avec les exports bruts de 2023 à 2025, et `RECENT` et `SORTIE` avec deux chemins absolus distincts encore inexistants. Lancer sous le [budget CPU partagé](cpu-budget.md). La campagne utilise Docker sous un quota de deux CPU sans affinité imposée.

```sh
set -eu
S=scripts/forecast-d03/prevoir47
python3 -B scripts/forecast-d03/prevoir42/repli_sources.py "$BRUT" "$RECENT"
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli47.py" evaluate "$HISTO" "$RECENT" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli47.py" audit "$HISTO" "$RECENT" "$SORTIE"
```

Le code `1` indique un refus scientifique et conserve le journal et les scores. Le code `2` signale une erreur de contrat ou de lecture. Dans `scores.json`, `robuste` désigne le candidat. Dans le journal, la même prévision figure sous `secours47`. Les temps de calcul dépendent de la charge de la machine.

Le [CSV d’exemple de Prévoir 42](prevoir42.md#émettre-une-prévision) permet de lancer une prévision unitaire avec les heures de réception des mesures.

```sh
python3 -B scripts/forecast-d03/prevoir47/cli47.py predict mesures.csv \
  --issue 2022-12-12T10:00:00Z --reception horaire
```

Le périmètre couvre les agrégats à un horizon d’une heure. Des heures de réception réelles, des données aux points de livraison et des prévisions de météo disponibles à l’émission restent nécessaires pour étendre l’évaluation.
