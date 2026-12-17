# D03 · Évaluation indépendante des intervalles de prévision sur janvier à octobre 2026

## Gel préalable

Cette expérience complète la [campagne historique](README.md). Le [plan 2026](plan26.json), les deux programmes de calcul et de lecture, les tests et les dépendances historiques apparaissent dans le [manifeste de gel](freeze26.sha256). Le protocole est défini avant consultation des exports 2026 ou de statistiques sur leurs cibles. Les essais de développement utilisent uniquement des séries synthétiques. Les chiffres 2025 ont motivé le choix d’une correction, sans sélection sur la nouvelle période. Toute modification après ouverture des exports impose de conserver le premier verdict et de distinguer l’analyse exploratoire ultérieure.

L’essai ne modifie aucun comportement par défaut. Le modèle ponctuel, le calendrier des émissions, les points de comparaison et les règles de refus restent fixes. La correction est identique pour les dix couples série et scénario. L’état d’apprentissage est propre à chaque couple. Une insuffisance sur un seul couple empêche de qualifier la correction pour l’ensemble.

## Échantillon, horloges et observations

La grille contient 7 296 débuts de créneaux, du 1er janvier 2026 inclus au 1er novembre 2026 exclu, à minuit Europe/Paris. Chaque prédiction concerne le créneau d’une heure qui commence à l’émission. Le parcours avance en UTC. Les journées du 29 mars et du 25 octobre comptent 23 et 25 émissions. Les deux heures locales de 02 h en octobre ont des instants UTC distincts.

Les [trois exports 2023 à 2025](sources.json) restent inchangés et conservent leurs SHA-256. Le dernier jour gazier de distribution commence le 31 décembre 2025 à 06 h. Ses six dernières heures sont des cibles de la nouvelle période. Elles ne servent ni à choisir les constantes ni à initialiser une prévision avant leur réception. Le dernier jour gazier d’octobre 2026 est vérifié comme ligne source. Ses six dernières heures civiles, situées en novembre, sont exclues de l’évaluation comme de la calibration.

Les trois nouveaux exports reprennent les noms et identifiants ODRÉ de la campagne historique avec le filtre de date de ligne `date >= date'2026-01-01' and date < date'2026-11-01'`. Les fichiers sont stockés hors dépôt, dans un autre répertoire. Leur empreinte est enregistrée avant traitement. Le calcul historique lit les lignes antérieures selon les conventions de D03. Le [lecteur des nouvelles observations](../../../scripts/forecast-d03/protocol26.py) applique les règles suivantes.

* Seules les lignes `Définitif` sont recevables. Une valeur provisoire ne remplace jamais une valeur manquante. Les doublons définitifs des composantes utilisées, dates hors extraction, heures invalides, valeurs négatives ou non finies et totaux journaliers incohérents sur les lignes complètes entraînent un refus de la preuve. Tolérance historique sur les totaux de 0,5 % ou 1 MWh, selon la plus grande.
* La distribution nationale et régionale commence à 06 h, les centrales à 00 h. Les lignes qui traversent l’heure manquante ou répétée sans identification du décalage sont écartées, comme dans D03. Les jours gaziers concernés commencent le 28 mars et le 24 octobre. Pour les centrales, les lignes concernées commencent le 29 mars et le 25 octobre.
* Pour une ligne nouvelle incomplète, seule une heure où toutes les composantes définitives de la série sont disponibles peut être retenue. Aucune somme régionale partielle n’est admise. Une heure manquante ne retire pas rétroactivement les heures déjà utilisables de cette ligne. Cette règle diffère du retrait de la ligne entière dans le traitement historique, conservé tel quel pour les anciens fichiers. Les deux intervalles utilisent toujours les mêmes observations.
* Les cinq séries sont la distribution NaTran, la distribution Teréga, la distribution en Île-de-France, la distribution en Occitanie et les centrales NaTran. Les quatre premières reprennent le calendrier avec correction récente. Les centrales reprennent la persistance. Ces choix sont ceux de la sélection principale de 2024. Le scénario de sensibilité, dépourvu de comparaison historique commune aux quatre méthodes, reprend aussi ces choix.
* Dans `main`, une valeur entre à l’heure de fin du créneau augmentée d’une heure. Dans `sensitivity`, elle entre à la fin de la ligne de 24 h augmentée de 24 h. Une réception à l’instant exact de l’émission est admise. Les arrivées simultanées sont traitées par ordre croissant d’heure mesurée. La cible finale peut être reçue après octobre pour le calcul des scores.

Les délais sont simulés sur des fichiers définitifs. Les heures de publication et les versions antérieures à une révision ne sont pas disponibles. L’essai évalue donc un historique conditionné par ces hypothèses, sans prouver une performance en exploitation réelle.

## Calcul figé

Le [calcul](../../../scripts/forecast-d03/evaluate26.py) reprend le parcours temporel de [D03](../../../scripts/forecast-d03/forecast.py) à partir du 1er janvier 2023. Les paramètres du point sont ceux du [plan historique](evaluation-plan.json). Le seuil de pointe est le 95e centile empirique des cibles 2024 reçues au plus tard au premier minuit de 2025 dans le scénario considéré. Le rang est arrondi à l’entier supérieur. Toute valeur égale ou supérieure au seuil est une pointe. Les étiquettes de pointe n’interviennent jamais à l’émission.

Les deux intervalles sont centrés avant troncature sur le même point `f`. Pour un rayon `r`, les bornes inclusives sont `max(0, f − r)` et `f + r`. Le témoin historique utilise les erreurs absolues déjà reçues dont l’heure cible se situe dans les 60 derniers jours de 24 h, limite inférieure comprise. Le rayon est la valeur de rang `ceil(0,90 × (n + 1))` parmi les `n` erreurs triées, avec au moins 48 erreurs.

L’alternative cherche à distinguer un changement récent de dispersion d’un effet d’heure locale. Les erreurs très grandes d’une seule heure ne doivent pas déterminer à elles seules l’échelle. À partir du 1er janvier 2025, elle applique dans l’ordre les opérations suivantes.

1. Lors de chaque réception, récupérer la prévision ponctuelle émise pour l’heure mesurée. Ajouter son erreur absolue aux fenêtres brutes. Si une échelle avait été produite à cette émission, enregistrer l’erreur absolue divisée par cette échelle mémorisée. Les valeurs futures ne permettent jamais de recalculer une échelle ancienne.
2. Si un intervalle corrigé avait été émis, augmenter le niveau de 18 points de base après un dépassement ou le diminuer de 2 points de base après un succès. Le borner après chaque réception entre 8 000 et 9 700 points de base. Le niveau commence à 9 000. Le déplacement moyen est nul à 90 % de succès hors saturation. Les petits incréments limitent l’effet d’un arrivage groupé. Le niveau et les fenêtres restent continus au passage en 2026.
3. Calculer le troisième quartile empirique des erreurs brutes sur 60 jours, sur les 7 derniers jours et dans le bloc de 6 heures civiles de l’émission durant les 60 derniers jours. Les blocs commencent à 00, 06, 12 et 18 h. Le rang est `ceil(0,75 × n)`. Il faut 48 erreurs pour le quartile global. Pour une sous-fenêtre plus petite, reprendre le quartile global. L’échelle combine les quartiles global, récent et du bloc avec les poids respectifs de 25 %, 50 % et 25 %. Ces poids donnent la moitié de l’influence à une semaine récente et conservent une référence de période plus longue. Un plancher de 1 MWh évite la division par zéro dans les périodes de faible activité.
4. Si au moins 48 erreurs normalisées sont reçues dans la fenêtre de 60 jours, multiplier l’échelle courante par leur valeur de rang `ceil(niveau × (n + 1) / 10 000)`. Sinon, ou si le point manque, s’abstenir pour l’intervalle corrigé. Les limites de niveau garantissent un rang valide dès 48 erreurs.

L’adaptation utilise uniquement les informations reçues. Elle n’implique aucune garantie de couverture théorique sous dépendance temporelle, changement de régime ou révision des observations.

## Mesures et décision

Le rapport donne les émissions, cibles disponibles, points, intervalles disponibles de chaque type et paires évaluables. Il donne séparément les résultats sur la période, sur les pointes et sur les jours civils incomplets. Un jour est incomplet si le nombre de cibles est inférieur à ses 23, 24 ou 25 heures réelles. Un jour sans cible reste dans le dénominateur d’émission. Le JSON indique les heures manquantes par date. Le biais est la moyenne des prévisions moins les valeurs publiées. La MAE est la moyenne des erreurs absolues. Ces deux mesures portent sur tous les couples point et cible disponibles. Les mesures d’intervalle portent sur leur intersection avec les deux intervalles disponibles.

La couverture est la proportion d’observations comprises entre les bornes. La largeur est la moyenne de `U − L`. Le score de Winkler à 90 % est la moyenne de `U − L + 20 × max(L − y, y − U, 0)`. La pénalité vaut deux fois l’inverse de la probabilité de dépassement visée de 10 %. Un score faible est préférable. MAE, biais, largeur et score sont en MWh PCS à 0 °C par créneau. Une mesure sans observations reste indéfinie.

Chaque série dans chaque scénario doit satisfaire simultanément les conditions suivantes, sur les valeurs avant arrondi.

| Critère | Condition obligatoire |
|---|---|
| Comparabilité | Toutes les heures étiquetées sont appariées, au moins 6 567 sur 7 296 et au moins 100 pointes |
| Couverture corrigée | Entre 89 % et 91 % inclus |
| Distance à 90 % | Au plus celle du témoin augmentée de 0,25 point de pourcentage |
| Largeur moyenne | Au plus 105 % du témoin |
| Winkler moyen | Strictement inférieur au témoin et au plus 99,5 % de celui-ci |
| Pointes | Au moins 85 % de couverture et score de Winkler au plus égal au témoin |

Le plafond de largeur et l’amélioration obligatoire du score empêchent qu’un simple élargissement arbitraire soit déclaré meilleur. Ces seuils d’acceptation sont des choix de banc fixés en amont. Ils ne constituent pas un test de significativité. Il n’y a ni regroupement pondéré des séries ni compensation entre scénarios.

## Reproduction et contrôle indépendant

Depuis la racine du dépôt, définir `HIST` pour les trois anciens fichiers, `NEW` pour les trois nouveaux et `PROOF` pour un répertoire externe dédié et encore absent. Utiliser Python 3.11 ou supérieur avec les règles de fuseau Europe/Paris. Vérifier également l’empreinte du manifeste de gel avec celle conservée indépendamment avant l’acquisition.

```sh
set -eu
S=scripts/forecast-d03
D=docs/testing/forecast-d03
sha256sum -c "$D/freeze26.sha256"
taskset -c 0 python3 -B -m unittest discover -s "$S" -p test_forecast26.py
mkdir "$PROOF"
(cd "$NEW" && sha256sum distribution.csv regional.csv centrales.csv) > "$PROOF/new26.sha256"
taskset -c 0 python3 -B "$S/evaluate26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run"
taskset -c 0 python3 -B "$S/audit26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$PROOF/rapport26.md"
```

Le calcul écrit `predictions26.csv.gz` et `scores26.json` dans le nouveau répertoire externe. Le [lecteur indépendant](../../../scripts/forecast-d03/audit26.py) partage le contrôle des fichiers et l’import des observations avec le calcul. Il réimplémente les délais, la prévision ponctuelle, les fenêtres, les quantiles, l’évolution du niveau, les métriques et les critères. Il reconstitue directement les données calendaires et trie à neuf les erreurs admissibles. Il vérifie chaque ligne attendue, les 72 960 émissions, les dates de réception, les empreintes et le contenu du JSON avant de produire les tableaux. Les [tests synthétiques](../../../scripts/forecast-d03/test_forecast26.py) couvrent entre autres les corrections futures, les délais, les absences, les lignes provisoires, le passage à l’heure d’hiver et une borne falsifiée.

Un code de sortie 0 du lecteur indique une preuve cohérente et dix couples acceptés. Le code 1 conserve les tableaux et signale au moins un refus de qualification. Le code 2 signale une preuve invalide. Un échec du calcul ou une preuve incomplète interdit toute conclusion positive. Conserver les fichiers, journaux et statuts hors du dépôt, sans importer les CSV dans Git.
