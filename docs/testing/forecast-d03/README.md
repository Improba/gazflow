# D03 · Prévision horaire de la demande à partir des séries ODRÉ

L’essai prévoit l’énergie consommée pendant le créneau qui commence à l’heure d’émission UTC et se termine une heure plus tard. Il porte sur deux séries de distribution par opérateur, deux agrégats régionaux et la consommation des centrales à cycle combiné. Les opérateurs filtrés figurent dans les [sources](sources.json). Les exports publics ont une résolution agrégée, avec des cibles par série publiée et par zone. Les trois jeux sont ceux de la [distribution nationale](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), de la [distribution régionalisée](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) et des [centrales](https://www.data.gouv.fr/datasets/consommation-quotidienne-de-gaz-des-centrales-a-cycle-combine-gaz).

## Réaction à une variation de demande

La [correction du niveau](variation.md) suit mieux un décalage d’une journée,
mais prolonge à tort certaines pointes brèves. Sur les [exports déjà étudiés](variation-odre.md),
les effets diffèrent selon la série et le retard de réception. La sélection
des méthodes reste inchangée.

## Extension de janvier à octobre 2026

Le [test des intervalles sur une période réservée](resultats26.md) conserve la méthode ponctuelle choisie en 2024. Après vérification des 72 960 émissions, la correction est refusée dans les dix cas malgré une baisse du score moyen de Winkler. Voir les [critères initiaux](protocole26.md) et le [complément de relecture](arrondi26.md). Les résultats de 2025 et les choix par défaut sont conservés.

## Jeux et protocole figés

Le [manifeste](sources.json) identifie les exports 2023–2025 acquis le 16 décembre 2026 et leurs empreintes. L’heure de départ des lignes de distribution est 06 h en Europe/Paris. Les colonnes de 00 h à 05 h appartiennent à la date civile suivante. Bien que la table régionale affiche ses colonnes dans l’ordre civil, l’alignement de la valeur par date et heure avec la somme nationale a été contrôlé en 2023. Sur les heures 00 h, 02 h et 05 h, le décalage d’un jour fait passer l’écart relatif médian de moins de 0,04 % à environ 10–13 %. Pour les centrales, l’horodatage source est contrôlé à minuit local. Les lignes qui traversent un changement d’heure et dont les colonnes ne discriminent pas les décalages sont écartées sans imputation. Les centrales contiennent aussi des lignes provisoires qui sont exclues.

Le [plan d’évaluation](evaluation-plan.json) fixe 2023 pour l’amorçage, 2024 pour sélectionner la méthode, 2025 pour l’évaluation hors échantillon. Noël, le 1er janvier et le 14 juillet 2025 sont définis avant l’évaluation. Les pointes correspondent au 95e centile des valeurs de sélection reçues au plus tard à la première émission de 2025. Ce même critère de disponibilité s’applique aux scores qui sélectionnent le modèle. Les fenêtres sont restées identiques pendant la préparation. Les règles définitives de repli sur les jours peu représentés et de coupure des dernières réceptions de 2024 ont été inscrites avant la lecture des résultats.

Les exports définitifs ne donnent pas la date à laquelle chaque valeur horaire était effectivement accessible. Le scénario principal place cette réception une heure après la fin du créneau. Le test de sensibilité la place 24 h après la fin de la ligne journalière. Les deux scénarios rejouent les arrivées en ordre chronologique et distinguent la couverture de chaque méthode du sous-ensemble commun utilisé pour comparer les MAE. Il s’agit d’une évaluation rétrospective conditionnée à ces calendriers de réception. L’essai utilise calendriers et historiques. Aucune archive de prévisions météo alignée sur l’heure d’émission n’a été vérifiée pour ces séries. [ERA5](https://www.ecmwf.int/en/forecasts/datasets/complete-era5-global-atmospheric-reanalysis) assimile des archives d’observations. Une température réalisée aurait introduit de l’information future dans ce protocole.

| Méthode | Entrées accessibles à l’émission |
| --- | --- |
| Persistance | Dernière mesure horaire reçue, classée par date de mesure |
| Même heure | Créneau de même heure civile la veille, s’il est reçu |
| Semaine précédente | Créneau de même heure civile sept jours plus tôt, s’il est reçu |
| Calendrier et correction récente | Médiane des occurrences du créneau des 56 derniers jours par type de jour. Repli déclaré pour les jours ou catégories rares, puis correction par la médiane des derniers résidus horaires reçus |

Les intervalles à 90 % utilisent le quantile corrigé des erreurs absolues déjà reçues, avec une fenêtre de 60 jours et au moins 48 erreurs terminées. Leur couverture est vérifiée empiriquement sur les séries. Le biais est la prévision moins la valeur publiée. Les erreurs, les largeurs et les MAE sont en MWh PCS 0 °C par créneau.

## Reproduire et vérifier

Placer les trois CSV figés hors du dépôt sous les noms du manifeste. L’API d’export publique est `https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/{identifiant}/exports/csv`, avec le filtre `where=date >= date'2023-01-01' and date < date'2026-01-01'`. Le programme vérifie leurs SHA-256 avant de les ouvrir pour le calcul. Depuis la racine du dépôt, utiliser Python 3.11 ou supérieur et la bibliothèque standard.

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/forecast-d03 -v
PYTHONDONTWRITEBYTECODE=1 python3 scripts/forecast-d03/evaluate.py /chemin/exports-odre /chemin/nouveau-dossier-preuves
PYTHONDONTWRITEBYTECODE=1 python3 scripts/forecast-d03/audit.py /chemin/nouveau-dossier-preuves docs/testing/forecast-d03/evaluation-plan.json
```

Le CSV gzip contient les prédictions faites sur la grille fixée, les étiquettes disponibles, les bornes, puis la dernière date de réception des entrées et des résidus. Le JSON contient les dénominateurs d’émission, d’étiquetage et de comparaison commune, ainsi que les scores par série et scénario. L’audit recalcule les métriques depuis le CSV, vérifie les empreintes des preuves, les bornes temporelles des fenêtres et l’absence de réception postérieure à l’émission dans les entrées consignées. Les tests négatifs modifient les observations futures, retardent une réception et présentent des données invalides. Le témoin périodique vérifie l’égalité exacte à 24 heures et à une semaine.

## Résultats 2025

Les trois exports contiennent 20 794 lignes brutes, dont 1 096 lignes provisoires des centrales exclues. Après retrait des six lignes de changement d’heure par série sur 2023–2025, les quatre séries de distribution ont 1 090 journées complètes et les centrales en ont 1 060. Le scénario principal permet la comparaison des quatre méthodes sur 8 616 créneaux par série de distribution et 7 728 créneaux de centrales en 2025.

| Série | MAE persistance | MAE même heure | MAE semaine précédente | MAE calendrier | Méthode sélectionnée en 2024 | Biais 2025 de la méthode retenue | Couverture 2025 de son intervalle |
| --- | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| Distribution hors Teréga | 2 853,6 | 2 421,9 | 5 169,7 | 1 905,3 | Calendrier | +36,4 | 88,6 % |
| Distribution Teréga | 296,4 | 230,4 | 487,9 | 204,4 | Calendrier | +5,3 | 87,8 % |
| Île-de-France | 639,2 | 628,3 | 1 416,5 | 505,3 | Calendrier | +4,3 | 87,8 % |
| Occitanie | 197,4 | 147,3 | 300,6 | 133,2 | Calendrier | +2,7 | 87,8 % |
| Centrales | 725,4 | 1 308,0 | 2 263,1 | 1 140,5 | Persistance | −0,5 | 89,9 % |

Par rapport à la meilleure référence simple sélectionnée en 2024, le gain de MAE 2025 est de 21,3 % pour la distribution hors Teréga, 11,3 % pour Teréga, 19,6 % pour l’Île-de-France et 9,6 % pour l’Occitanie. Pour les centrales, l’essai confirme le choix de la persistance.

| Série | Pointes 2025 comparables | MAE aux pointes | Biais aux pointes | Couverture aux pointes | MAE sur les trois fériés | Couverture sur les trois fériés |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution hors Teréga | 491 | 2 622,7 | −1 206,0 | 89,8 % | 1 756,0 | 95,8 % |
| Distribution Teréga | 403 | 391,4 | −223,0 | 85,4 % | 199,6 | 95,8 % |
| Île-de-France | 607 | 694,1 | −276,8 | 89,5 % | 388,1 | 100,0 % |
| Occitanie | 383 | 278,2 | −184,9 | 82,8 % | 110,6 | 100,0 % |
| Centrales | 393 | 1 115,6 | −780,9 | 88,3 % | 514,8 | 88,9 % |

Les chiffres de ce deuxième tableau concernent la méthode sélectionnée pour chaque série. Chaque cohorte de jours fériés compte 72 créneaux appariés. Pour Noël seul, le calendrier donne une MAE de 523,6 MWh en Île-de-France contre 751,1 pour la persistance, alors que sur les centrales la persistance donne 934,4 MWh contre 2 219,1 pour le calendrier.

La sensibilité à une publication journalière décalée de 24 h rend la référence « même heure la veille » indisponible sur tous les horizons. Le fichier des scores donne les résultats par méthode pour cette hypothèse, avec leurs dénominateurs. L’absence de cas communs empêche de reconduire le classement à quatre. Les pointes restent sous-estimées même avec les méthodes retenues dans le scénario principal.

Le fichier `predictions.csv.gz` de la preuve a pour SHA-256 `4a686ff748a5479bdf20f49c92e24b0b635a4146fe3d1ea2c05e44fb8b805198`. L’audit recalcule 320 ensembles de métriques, appariés et individuels. Il contrôle 701 760 lignes et vérifie que les entrées des 610 450 prévisions et des 610 440 intervalles étaient reçues au plus tard à l’émission sous l’hypothèse concernée.
