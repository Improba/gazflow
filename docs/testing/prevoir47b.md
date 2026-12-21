# R12 D03 · Déclenchement du recalage sur retard de réception

[Prévoir 47](prevoir47.md) améliore la prévision sur les créneaux supprimés en simulation. Un émetteur opérationnel connaît l’heure et les réceptions, alors que le début exact d’une suppression et les futures cibles lui sont cachés. Prévoir 47b teste le déclenchement du même recalage à partir de la seule cadence nominale. Cet essai préenregistré après Prévoir 47 utilise une réserve ultérieure et disjointe. [Registre R12](../plans/plan-implementation-simone.md#registre-des-23-usages)

## Règle et chronologie

À chaque émission, le moteur identifie le créneau le plus récent parmi les mesures déjà reçues. Il publie la sortie de Prévoir 47 si la dernière réception utile remonte au moins à la cadence nominale, une heure dans le scénario horaire et 24 h dans le scénario différé. Sinon il publie celle de Prévoir 46. Prévoir 47 conserve son calage en parallèle, avec les mêmes donneurs, paramètres, groupes d’âge et intervalles. Sa règle d’âge supérieur à quatre heures reste applicable quand le recalage est sollicité. Le seuil d’abstention de sept jours continue de s’appliquer.

Cette décision ne reçoit ni les dates de perte ni l’heure d’arrivée d’une future mesure. Le lecteur ODRÉ rejette les lignes définitives en double. La concaténation exige des créneaux strictement croissants et le moteur rejette les observations dupliquées avant sa première émission. L’index des réceptions est consulté pour le dernier créneau déjà révélé par le rejeu causal. Le contrat porte sur des mesures définitives uniques par créneau. Des corrections successives demanderaient un historique de versions accessible à chaque émission.

Le retard devient observable à la première échéance sans réception utile. En différé, une perte simulée peut commencer pendant qu’un lot antérieur reste le dernier lot attendu. Un lot partiel peut aussi masquer des créneaux absents. Une rupture de cadence peut suivre une ligne exclue au passage à l’heure d’hiver. Le journal distingue l’échéance manquée, le recalage effectivement publié et l’appartenance au créneau de perte, connue lors de la notation.

## Protocole gelé

Le [plan de campagne](../../scripts/forecast-d03/prevoir47b/plan.json) fixe les dates, les cadences et la règle. Il fige le code, la politique, les sources et les critères D03-42 avant le calcul des scores. Le candidat utilise les mêmes exports de 2021–2022 et 2023–2025 que [Prévoir 47](prevoir47.md#protocole-gelé). La réserve couvre octobre à décembre 2023, en dehors des fenêtres notées des campagnes publiées. Cette période a déjà servi d’amorce et de contrôle ponctuel d’alignement dans D03. [Jeux et protocole D03](forecast-d03/README.md#jeux-et-protocole-figés) · [Critères D03-42](../../scripts/forecast-d03/prevoir42/plan.json)

- L’amorce débute en juin 2023. Août et septembre servent à la sélection des références, parmi la persistance, la même heure civile la veille et la même heure civile une semaine avant. Seules comptent les cibles reçues au premier minuit d’octobre à Paris, et les références éligibles se comparent sur leurs cibles communes. Le seuil annuel de pointe reste le 95e centile des valeurs de 2022 reçues à la coupure, calculé par série et scénario. Les 11 novembre et 25 décembre forment la cohorte atypique.
- Quatre scénarios croisent les deux délais habituels avec la présence ou l’absence de deux suppressions permanentes, de 12 h à partir du 15 novembre à 04 h UTC et de 72 h à partir du 13 décembre à 04 h UTC. Sept agrégats sont évalués, avec des recouvrements entre distributions nationales et régionales. Les cibles des créneaux supprimés restent évaluables dans le journal.
- Les critères inchangés comparent chaque méthode à la référence sélectionnée. Ils exigent 95 % de cibles sur la grille et 95 % de paires parmi les cibles, au moins 20 paires en pointe, une erreur absolue moyenne (MAE) totale strictement inférieure, aucune hausse en pointe, les jours atypiques ou pendant les pertes, et au moins 85 % de couverture avec un intervalle sur au moins 95 % des cibles.
- Les comparaisons entre secours utilisent les cibles communes, pendant les pertes, en dehors et durant les 48 h de reprise. Chaque témoin refait un préfixe de 14 jours jusqu’au 15 décembre à minuit à Paris, avec une mutation et un retrait des mesures reçues plus tard. Il vérifie l’égalité des points, des bornes, de la provenance temporelle et du déclenchement. L’audit reconstruit les réceptions, le déclenchement et les scores depuis le journal.

## Résultats

**Le déclenchement sur retard ne passe pas le critère global.** Quatre cas sur 28 respectent tous les critères, contre deux pour Prévoir 45, trois pour Prévoir 46 et cinq pour Prévoir 47 sur la même réserve. Les quatre réussites concernent la Bretagne et le Grand Est en réception horaire, avec et sans suppressions. Les refus se recoupent, avec 19 défauts de couverture sur la réserve, 16 supports de pointe insuffisants, deux hausses d’erreur lors des jours atypiques et une pendant les pertes. Selon la série, seules 16 à 45 pointes sont appariées. Quatre séries de distribution ont moins de 20 paires dans les quatre scénarios. Cette réserve ne permet pas de conclure à la fiabilité en pointe.

**Pendant les 84 heures de perte, la MAE baisse dans un cas sur 14 face à Prévoir 46 et dans trois face à Prévoir 45.** Face à Prévoir 47, le déclenchement améliore cinq cas et en dégrade deux, tous en différé. Les sept cas horaires reproduisent exactement les points de Prévoir 47 pendant les pertes. Les quatre secours du tableau ont les 84 cibles en commun dans chaque cas. La MAE est exprimée en MWh PCS à 0 °C.

| Série | Réception | MAE Prévoir 45 | Prévoir 46 | Prévoir 47 | Prévoir 47b |
| --- | --- | ---: | ---: | ---: | ---: |
| Distribution NaTran | Horaire | 1 877,4 | 1 151,5 | 4 873,3 | 4 873,3 |
| Distribution Teréga | Horaire | 380,7 | 295,7 | 491,2 | 491,2 |
| Île-de-France | Horaire | 408,9 | 274,4 | 1 379,1 | 1 379,1 |
| Occitanie | Horaire | 254,0 | 198,7 | 312,8 | 312,8 |
| Bretagne | Horaire | 122,2 | 92,6 | 147,5 | 147,5 |
| Grand Est | Horaire | 438,7 | 374,2 | 478,1 | 478,1 |
| Centrales NaTran | Horaire | 1 502,6 | 1 833,1 | 2 119,8 | 2 119,8 |
| Distribution NaTran | Différée | 2 405,5 | 1 930,6 | 4 850,2 | 2 902,5 |
| Distribution Teréga | Différée | 400,1 | 416,2 | 551,7 | 463,0 |
| Île-de-France | Différée | 561,9 | 478,2 | 1 402,7 | 828,3 |
| Occitanie | Différée | 268,6 | 282,6 | 353,1 | 304,6 |
| Bretagne | Différée | 145,5 | 113,7 | 156,3 | 115,2 |
| Grand Est | Différée | 516,2 | 406,3 | 466,1 | 487,9 |
| Centrales NaTran | Différée | 2 008,2 | 1 985,2 | 1 773,4 | 1 959,6 |

En réception horaire, le recalage s’active durant 76 des 84 heures de perte par série. En différé, il ne s’active durant aucune des 12 heures de la première perte. Pendant la seconde, il s’active durant 23 heures pour chaque distribution et cinq pour les centrales. En l’absence de suppressions, le passage à l’heure d’hiver entraîne 23 activations par série en horaire et 25 en différé.

Hors des 84 heures de perte, la MAE baisse face à Prévoir 46 dans 23 cas sur 28, avec des gains d’au plus 2,8 % et une hausse d’au plus 2,0 %. Face à Prévoir 45, elle baisse dans 24 cas, reste égale dans un et augmente dans trois. Face à Prévoir 47, elle baisse dans cinq cas, reste égale dans quatorze et augmente dans neuf. Pendant les 48 heures de reprise, la MAE baisse dans 12 des 14 cas face à Prévoir 46. La couverture des intervalles de Prévoir 47b s’étend de 78,5 à 90,2 % sur toute la réserve et de 89,3 à 100 % pendant les pertes. Le bénéfice de Prévoir 47 pendant les pertes de janvier à mars n’est pas reproduit sur les pertes d’octobre à décembre, avec ou sans déclenchement sur retard.

La réserve compte 61 852 émissions, avec 2 184 cibles disponibles par cas sur 2 209 créneaux. L’audit vérifie 102 844 émissions, sélection comprise, dont 1 568 recalages. Les 28 témoins préenregistrés retrouvent les mêmes 337 émissions par cas, avec 379 à 450 mesures retirées ou mutées. Leurs 280 activations se trouvent dans les sept témoins horaires avec suppressions. Le préfixe s’arrête avant l’échéance manquée en réception différée. Deux témoins complémentaires en différé avec suppressions, arrêtés au 17 décembre, reproduisent chacun 337 émissions avec 379 mesures ultérieures mutées ou retirées. Ils incluent 43 activations pour la distribution NaTran et 25 pour les centrales NaTran. Un test dédié confirme le refus d’une révision ultérieure sur un créneau identique.

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel | `35dc1435e296f08ee4081ee803442bf31b5fb3de3055ca277e8d5fdef17698a9` |
| Journal compressé | `3acb4788e0cd935e3e62d1ff1140271c145bc56cdb0f7217412a196a466d6c8d` |
| Scores | `250c25ff8d20e64793db5c6d1ad82ce7d76d01c64771cf8b29ab09843afc71a2` |
| Audit du journal | `a9b7389076a6c3471a5e864b97e3fae2f298d7a1a8050df5426d783f3b084814` |

## Reproduction

Utiliser Python 3.11 ou supérieur et les données de fuseaux IANA. Obtenir les deux projections ODRÉ vérifiées suivant la [recette Prévoir 47](prevoir47.md#reproduction). Définir `HISTO` et `RECENT` avec leurs chemins absolus, et `SORTIE` avec le chemin absolu d’un répertoire neuf. Exécuter depuis la racine du dépôt sous le [budget CPU partagé](cpu-budget.md). La campagne utilise Docker sous un quota de deux CPU sans affinité imposée.

```sh
set -eu
S=scripts/forecast-d03/prevoir47b
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli47b.py" evaluate "$HISTO" "$RECENT" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli47b.py" audit "$HISTO" "$RECENT" "$SORTIE"
```

Le code `1` indique un refus scientifique et conserve le journal et les scores. Le code `2` signale une erreur de contrat ou de lecture. Dans `scores.json`, `robuste` désigne la politique déclenchée par le retard. Dans le journal, elle figure sous `secours47b`, avec `reception_utile_utc` et `retard_detecte`.
