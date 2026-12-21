# R12 D03 · Prévision pendant les interruptions de réception

Le calcul vise la consommation agrégée du créneau d’une heure qui commence à l’émission. Les valeurs sont exprimées en MWh PCS à 0 °C. Cet essai examine un secours qui apprend sur des exercices de réception interrompue, puis s’active selon l’âge de la dernière mesure et sa réception. Il reprend les trois références fixes D03, le repli en ligne de décembre 2022 et le secours de prévoir45. [Registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages) · [D03](forecast-d03/README.md) · [Prévoir42](prevoir42.md) · [Prévoir45](prevoir45.md)

## Protocole gelé

Le [plan de campagne](../../scripts/forecast-d03/prevoir46/plan.json) fixe les dates, les paramètres du secours et les empreintes des trois exports avant le premier calcul sur la réserve. La campagne utilise la projection ODRÉ de 2021 et 2022 déjà archivée. Le lecteur garde ses règles sur les lignes définitives, l’intégrité des totaux et l’ambiguïté au changement d’heure. Les sept agrégats couvrent NaTran et Teréga au niveau national, quatre séries régionales et les centrales NaTran. Les agrégats nationaux et régionaux se recouvrent. [Distribution nationale](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) · [Distribution régionale](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) · [Centrales NaTran](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/)

- L’amorce débute en septembre 2021. Janvier et février 2022, période déjà évaluée par prévoir45, servent à la sélection de la référence fixe avant la coupure du 1er mars à minuit à Paris. Les références qui couvrent au moins 95 % des cibles reçues à la coupure se comparent sur leurs cibles communes. Le seuil de pointe propre à chaque série est le 95e centile des valeurs de 2021 reçues à cette coupure.
- La réserve couvre les 1 463 créneaux UTC des mois civils de mars et avril 2022 à Paris. Le passage à l’heure d’été retranche un créneau. Le dimanche et le lundi de Pâques, les 17 et 18 avril, forment la cohorte des jours atypiques. Cette réserve est disjointe des campagnes publiées, dont janvier et février 2022, décembre 2022, 2025 et 2026.
- Les régimes de réception sont deux heures après le début du créneau ou 24 h après la fin de la ligne publique. Chacun est rejoué en présence et en l’absence de deux suppressions permanentes, de 12 h à partir du 16 mars à 04 h UTC et de 72 h à partir du 20 avril à 04 h UTC. Les cibles des créneaux supprimés restent évaluables dans le journal. Chaque perte et les 48 heures qui suivent sont aussi évaluées.
- Les critères par série et scénario reprennent [D03-42](../../scripts/forecast-d03/prevoir42/plan.json). Ils exigent 95 % de cibles sur la grille et 95 % de paires avec la référence parmi ces cibles, au moins 20 paires en pointe, une MAE totale strictement inférieure, aucune hausse en pointe, les jours atypiques ou pendant les pertes, et au moins 85 % de couverture avec un intervalle sur au moins 95 % des cibles. Les verdicts utilisent les valeurs avant arrondi.

## Secours en cas de retard

La prévision publiée vient de prévoir45 tant que la dernière mesure disponible a quatre heures d’âge au plus ou que sa réception remonte à moins d’une cadence nominale. Cette cadence vaut une heure en réception horaire et 24 h en réception différée. Le secours choisit alors le groupe d’âge simulé le plus proche. Il reprend prévoir45 si la comparaison de ses propositions manque de données communes. L’âge se mesure depuis le début du dernier créneau observé et l’abstention de prévoir45 au-delà de sept jours continue de s’appliquer.

Chaque heure, un exercice masque les mesures dont le créneau est plus récent que la coupure fictive. L’âge cible parcourt 12, 36, 60, 84, 120 et 156 h selon le jour ordinal et l’heure UTC. Un exercice requiert une mesure à la coupure fictive déjà reçue lors de l’émission. Les propositions disponibles sont la persistance, la même heure civile une semaine avant, le profil médian par type de jour et ce profil recalé. Le profil examine jusqu’à 42 jours et utilise au plus douze donneurs. Pour les week-ends et les jours fériés fixes du moteur D03, il élargit la recherche aux autres jours non ouvrés si le type exact donne moins de trois donneurs. Le profil recalé applique à chaque donneur la médiane des écarts de niveau calculée sur le créneau de la dernière mesure de l’exercice et les sept précédents, avec au moins quatre paires. Le poids de cette correction a une demi-vie de 48 h. Les heures civiles répétées restent exclues comme ancres saisonnières.

La comparaison des propositions prend leurs erreurs absolues sur les cibles communes des exercices des 28 derniers jours, dans le groupe d’âge courant et après réception des cibles. Elle exige deux propositions et au moins 48 erreurs communes. La moyenne pondérée des propositions utilise le carré du rapport entre la meilleure erreur et l’erreur de la méthode. En présence d’une erreur nulle, seules les propositions à erreur nulle comptent. L’intervalle est centré sur le niveau publié. Son rayon utilise le maximum entre le rayon de prévoir45 et le rayon empirique à 90 % des exercices de ce groupe, parmi ceux qui sont disponibles. La borne basse est ramenée à zéro. Les cibles supprimées du flux de réception ne participent ni à la pondération ni au calage. La règle constitue un test de robustesse à la fraîcheur sur les télémesures simulées. La couverture se mesure sur les heures réellement évaluées.

## Lecture des scores

Les trois méthodes de secours sont comparées à chaque référence sur l’intersection des cibles où les quatre méthodes émettent. Le journal conserve aussi les supports de chaque paire, l’intersection des trois secours seuls et l’intersection stricte des six méthodes. En réception différée, la veille stricte peut manquer. Une intersection vide a des scores absents. Une série peut perdre le soutien de la référence sélectionnée quand une ancre saisonnière fait partie des mesures supprimées.

Les scores comprennent l’erreur absolue moyenne (MAE), le biais, la couverture observée, la largeur moyenne et le score d’intervalle de Winkler. Les tests de mutation et de retrait comparent les points, les bornes, les réceptions utilisées et les modes jusqu’au 11 avril. Ils refont l’historique à partir des mesures reçues et modifient ou suppriment toutes celles qui parviennent après la coupure. La relecture recalcule les métriques et les verdicts depuis le journal, vérifie les sources et rapproche chaque émission, cible et réception de sa grille.

## Résultats

**Le secours passe un cas sur 28 et échoue au critère global.** Le seul cas accepté est le Grand Est en réception différée sans pertes, comme pour les deux secours précédents sur cette réserve. Les trois secours produisent un point pour chacune des 40 964 émissions de la réserve. Le lecteur exclut les 23 heures du changement d’heure pour chacune des séries. Il reste 1 440 cibles par cas. Sur l’ensemble de la réserve, le secours réduit la MAE de la référence sélectionnée dans les 28 cas, celle du repli 42 dans les 28 cas et celle de prévoir45 dans 15 cas, chaque fois sur le support commun correspondant.

**Pendant les 84 heures de perte, la MAE diminue face à prévoir45 dans huit cas sur quatorze, face au repli 42 dans onze et face à la référence sélectionnée dans sept.** Face à prévoir45, la MAE diminue dans un cas sur quatorze pendant la perte de 12 h, reste identique dans sept cas et augmente dans six. Pour la perte de 72 h, elle diminue dans huit cas sur quatorze. Dans les 48 heures de reprise, elle diminue dans onze cas sur quatorze. Pendant les pertes, la MAE de prévoir46 baisse face à la persistance dans les quatorze cas et face à la semaine précédente dans six. Elle baisse face à la veille dans deux des sept cas horaires appariés. La veille n’émet aucune prévision en réception différée.

Les MAE ci-dessous concernent la référence sélectionnée et les trois secours sur leurs cibles communes pendant les pertes. Pour les comparaisons entre secours seuls, les 84 cibles sont disponibles dans chaque cas.

| Série | Réception | Référence sélectionnée | Paires | MAE référence | Repli 42 | Secours 45 | Secours 46 |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Distribution NaTran | Horaire | Veille | 36 | 806,3 | 806,3 | 1 629,2 | 2 305,1 |
| Distribution NaTran | Différée | Persistance | 84 | 6 662,1 | 5 423,8 | 5 247,4 | 5 355,7 |
| Distribution Teréga | Horaire | Veille | 36 | 383,4 | 505,5 | 422,2 | 411,9 |
| Distribution Teréga | Différée | Semaine | 84 | 667,6 | 749,9 | 652,4 | 679,4 |
| Île-de-France | Horaire | Veille | 36 | 258,0 | 352,4 | 530,8 | 623,8 |
| Île-de-France | Différée | Semaine | 84 | 837,4 | 1 049,8 | 1 005,7 | 984,3 |
| Occitanie | Horaire | Persistance | 84 | 388,7 | 377,9 | 245,5 | 226,3 |
| Occitanie | Différée | Persistance | 84 | 427,6 | 453,3 | 400,5 | 401,3 |
| Bretagne | Horaire | Persistance | 84 | 351,1 | 239,8 | 203,5 | 148,9 |
| Bretagne | Différée | Semaine | 84 | 141,6 | 378,5 | 300,4 | 274,3 |
| Grand Est | Horaire | Veille | 36 | 214,2 | 214,2 | 445,5 | 498,9 |
| Grand Est | Différée | Semaine | 84 | 651,9 | 738,4 | 664,5 | 606,2 |
| Centrales NaTran | Horaire | Persistance | 84 | 2 753,6 | 2 836,6 | 2 065,4 | 1 798,9 |
| Centrales NaTran | Différée | Persistance | 84 | 2 301,8 | 1 880,5 | 2 029,4 | 1 923,1 |

Les 21 activations par série en horaire et 23 en différé, dans les scénarios sans suppressions simulées, suivent les mesures exclues lors du passage à l’heure d’été. En présence de suppressions, le secours s’active pendant 76 des 84 heures de perte par série en horaire. En différé, il s’active pendant 24 heures pour les six distributions, et six pour les centrales. Le basculement dépend de la cadence attendue et du nombre d’erreurs communes disponibles.

La couverture sur les 84 cibles passe de 47,6–100 % avec prévoir45 à 88,1–100 % avec prévoir46. La largeur moyenne de l’intervalle augmente dans treize cas sur quatorze, jusqu’à atteindre quatre fois la largeur précédente en Occitanie avec réception horaire. Le score de Winkler baisse dans quatre cas sur quatorze. Sur l’ensemble de la réserve, la couverture de prévoir46 s’étend de 86,0 à 92,2 % et chaque cible reçoit un intervalle. Les refus viennent du support de pointe dans vingt cas, de l’erreur des jours atypiques dans dix-huit, du support apparié dans huit, de l’erreur en perte dans sept et de l’erreur en pointe dans quatre. Ils se recoupent. Quand la référence sélectionnée est saisonnière et que l’essai supprime des mesures, le support passe à 1 332 paires sur 1 440, soit 92,5 %.

Les 28 témoins de causalité conservent leurs 1 080 émissions chacun, avec entre 6 265 et 6 384 mesures tardives mutées ou retirées. Chaque témoin contient au moins 21 activations. L’audit relit 80 612 émissions, période de sélection comprise, et recalcule les scores de 187 412 cibles comptées avec les recouvrements entre cohortes et intersections. Sous deux CPU partagés, le 95e centile du calcul de prévoir46, prévoir45 inclus, va de 0,347 à 0,814 ms par cas. Le maximum relevé est de 32,28 ms.

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel | `3890c34b007784e8608ef9f7a14aad3a0f6702658a7ab61249d600e385c0d357` |
| Journal compressé | `c129f1e56e5ccfd2d9ac9d204ccaa8e52e9db13e7c876e0794a41df2d75e6811` |
| Scores de la première campagne | `60e96f19a03719838c9d93fd9e7a397ff1dddebb0e22ddb59d7e5f15962ae43a` |
| Audit du journal | `250783e74ea6de0bf63d808a84115f410ced38fc81230cb4fa396a6cbb19daf6` |

## Reproduction

Utiliser Python 3.11 ou supérieur et les données de fuseaux IANA. La [recette ODRÉ de 2021 et 2022](prevoir42.md#résultats-de-décembre-2022) décrit le téléchargement des trois archives et la projection régionale. Les trois empreintes de la projection sont fixées dans `plan.json`. Les fichiers publiés peuvent être révisés. Pour reproduire la preuve à l’identique, utiliser la projection qui correspond aux empreintes.

Depuis la racine du dépôt, définir `SOURCES` avec le chemin absolu de la projection et `SORTIE` avec le chemin absolu d’un répertoire neuf. Exécuter avec le [budget CPU partagé](cpu-budget.md). Le rejeu documenté ici utilise Docker sous un quota de deux CPU sans affinité imposée.

```sh
set -eu
S=scripts/forecast-d03/prevoir46
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli46.py" evaluate "$SOURCES" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli46.py" audit "$SOURCES" "$SORTIE"
```

Le code `1` indique un refus scientifique et conserve le journal et les scores. Le code `2` indique une erreur de contrat ou de lecture. Dans `scores.json`, `robuste` identifie le candidat dans les fonctions d’évaluation D03. Le journal l’identifie par `secours46`. Les minutes de rejeu et les latences par émission varient entre exécutions. Les latences du modèle avec prévoir45 excluent le chargement, l’ingestion commune, les comparaisons et l’écriture des preuves.

Le CSV de [prévoir42](prevoir42.md#émettre-une-prévision) permet de lancer la prévision unitaire. Le champ `secours46` indique les bornes, le mode et la provenance temporelle. L’option `--reception` fixe la cadence nominale en fonction de la source.

```sh
python3 -B scripts/forecast-d03/prevoir46/cli46.py predict mesures.csv \
  --issue 2022-04-21T10:00:00Z --reception horaire
```

Les réceptions sont simulées à partir de valeurs définitives. Le périmètre reste celui des agrégats, à un horizon d’une heure. Des réceptions réelles, des données aux points de livraison et des prévisions de météo à l’émission restent nécessaires pour étendre l’évaluation.
