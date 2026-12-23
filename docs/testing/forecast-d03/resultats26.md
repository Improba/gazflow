# D03-26 · Intervalles de demande horaire, janvier à octobre 2026

**Correction refusée sur les dix couples série et délai de réception.** Le score moyen de Winkler diminue partout, de 3,1 à 19,9 %. La couverture sort de la plage de 89 à 91 % dans six cas et s’écarte trop de la cible de 90 % dans six cas. La largeur dépasse le plafond dans deux cas et le score en pointe se dégrade dans six cas. Ces motifs se recoupent. Le [plan gelé](plan26.json) exigeait la réussite des dix cas séparément. Les réglages par défaut restent inchangés.

Le [protocole](protocole26.md) prolonge la [campagne 2025](README.md) sur une période réservée. À chaque heure, la prévision porte sur l’heure qui commence. La méthode de point choisie en 2024 reste identique pour les deux intervalles, calendrier avec correction récente pour les distributions et persistance pour les centrales. Les données ODRÉ sont des consommations agrégées définitives. Les deux calendriers de réception sont simulés. L’essai ne qualifie ni une prévision à un point de livraison ni un horizon J/J+1.

## Pourquoi conserver le témoin

En réception horaire, la couverture de la distribution hors Teréga progresse à 88,949 %, juste sous le minimum de 89 %. Sur Teréga et l’Occitanie, elle reste dans la plage demandée mais s’éloigne de 90 % de plus de 0,25 point par rapport à D03. Pour les centrales, l’intervalle ajusté couvre mieux les observations au prix de largeurs moyennes supérieures de 14,2 % et 10,8 % selon le délai, au-delà des 5 % autorisés.

Avec la réception différée, la couverture ajustée des quatre distributions reste sous 89 %. Le score en pointe de la distribution hors Teréga augmente de 23,4 %, celui de l’Île-de-France de 20,9 %. Même l’écart de 0,037 % en Occitanie entraîne un refus, le critère n’autorisant aucune dégradation en pointe. Ces seuils d’essai n’expriment pas une significativité statistique. La période a désormais été examinée. Une autre correction nécessiterait une nouvelle période réservée.

## Résultats par scénario

Chaque série et chaque scénario comptent 7 248 paires parmi 7 296 émissions, avant restriction aux pointes ou aux jours incomplets. La flèche va du témoin D03 à l’intervalle ajusté. La couverture est en pourcentage. L’erreur absolue moyenne (MAE), le biais de prévision, la largeur moyenne et le score de Winkler à 90 % sont en MWh PCS à 0 °C par heure évaluée. Un biais négatif correspond à une sous-estimation. Un score faible est préférable. Les refus utilisent les valeurs avant arrondi.

### Réception une heure après la fin du créneau

| Série | MAE | Biais | Couverture (%) | Largeur | Winkler | Motifs de refus |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Distribution hors Teréga | 1 655,6 | 72,3 | 88,231 → 88,949 | 7 494,8 → 6 942,8 | 11 310,3 → 9 064,8 | couverture |
| Distribution Teréga | 170,8 | 9,6 | 89,528 → 89,114 | 814,8 → 699,4 | 1 182,8 → 955,4 | distance à 90 % |
| Île-de-France | 440,1 | 11,6 | 87,514 → 88,838 | 1 917,2 → 1 792,0 | 2 852,5 → 2 342,0 | couverture, score en pointe |
| Occitanie | 113,7 | 6,1 | 89,970 → 89,335 | 542,2 → 461,5 | 759,5 → 622,1 | distance à 90 % |
| Centrales | 916,5 | −1,2 | 88,756 → 90,273 | 3 886,3 → 4 439,0 | 7 330,5 → 6 787,3 | largeur, score en pointe |

**Pointes.** Le seuil est le 95e centile des consommations de 2024 déjà reçues au premier minuit de 2025 pour ce scénario.

| Série | Seuil | Paires | MAE | Biais | Couverture (%) | Largeur | Winkler |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution hors Teréga | 56 703,0 | 202 | 1 852,6 | −484,3 | 99,505 → 92,574 | 10 295,6 → 8 255,0 | 10 430,0 → 9 575,4 |
| Distribution Teréga | 4 803,0 | 255 | 231,4 | −78,7 | 99,216 → 92,549 | 1 409,6 → 1 052,0 | 1 424,0 → 1 217,0 |
| Île-de-France | 13 626,0 | 212 | 699,0 | −152,2 | 91,038 → 85,377 | 2 751,0 → 2 549,0 | 3 281,2 → 3 473,9 |
| Occitanie | 3 288,0 | 268 | 154,6 | −61,2 | 98,134 → 93,657 | 958,7 → 700,7 | 973,1 → 823,3 |
| Centrales | 9 165,3 | 303 | 1 121,3 | −722,9 | 90,099 → 94,719 | 5 798,0 → 8 771,7 | 11 192,9 → 11 967,8 |

### Réception 24 h après la fin de la ligne journalière

| Série | MAE | Biais | Couverture (%) | Largeur | Winkler | Motifs de refus |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Distribution hors Teréga | 2 610,2 | 479,6 | 89,556 → 88,231 | 12 349,3 → 11 598,7 | 16 201,2 → 14 866,5 | couverture, distance à 90 %, score en pointe |
| Distribution Teréga | 252,5 | 49,6 | 90,287 → 88,590 | 1 180,3 → 1 082,2 | 1 655,1 → 1 552,1 | couverture, distance à 90 % |
| Île-de-France | 723,0 | 103,1 | 88,962 → 88,259 | 3 503,7 → 3 329,7 | 4 760,2 → 4 308,3 | couverture, distance à 90 %, score en pointe |
| Occitanie | 166,0 | 31,9 | 90,439 → 88,521 | 794,8 → 745,0 | 1 053,7 → 988,8 | couverture, distance à 90 %, score en pointe |
| Centrales | 2 353,9 | 935,6 | 88,135 → 89,321 | 8 669,0 → 9 607,1 | 12 726,1 → 12 328,5 | largeur, score en pointe |

**Pointes.** Le seuil est le 95e centile des consommations de 2024 déjà reçues au premier minuit de 2025 pour ce scénario.

| Série | Seuil | Paires | MAE | Biais | Couverture (%) | Largeur | Winkler |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution hors Teréga | 56 315,0 | 211 | 5 279,6 | −817,2 | 93,365 → 88,152 | 22 436,8 → 24 942,3 | 24 179,1 → 29 835,9 |
| Distribution Teréga | 4 750,0 | 266 | 578,7 | −307,3 | 95,113 → 92,857 | 2 270,6 → 2 214,9 | 2 875,2 → 2 800,2 |
| Île-de-France | 13 522,8 | 228 | 1 705,7 | −719,0 | 79,825 → 85,526 | 6 502,3 → 7 638,8 | 8 836,0 → 10 680,4 |
| Occitanie | 3 264,0 | 280 | 408,4 | −189,5 | 88,929 → 88,214 | 1 599,9 → 1 710,5 | 2 031,1 → 2 031,9 |
| Centrales | 9 167,3 | 303 | 3 846,2 | −3 659,2 | 76,898 → 89,769 | 12 861,0 → 16 062,6 | 18 540,8 → 20 092,0 |

## Jours civils incomplets

Les 48 heures sans cible de chaque série correspondent aux changements d’heure. Pour les distributions, les jours gaziers commencent à 06 h. Il manque 18 heures le 28 mars, 5 le 29 mars, 18 le 24 octobre et 7 le 25 octobre. Sur les 96 émissions de ces quatre jours, les 48 heures restantes sont appariées. Pour les centrales, les lignes du 29 mars (23 heures) et du 25 octobre (25 heures) sont entièrement exclues. Aucune mesure n’est définie sur ces deux journées.

| Délai | Distribution | MAE | Biais | Couverture (%) | Largeur | Winkler |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Horaire | Distribution hors Teréga | 2 210,7 | 139,6 | 68,750 → 100,000 | 7 704,6 → 12 852,1 | 14 512,0 → 12 852,1 |
| Horaire | Distribution Teréga | 144,6 | 11,7 | 72,917 → 100,000 | 731,3 → 921,2 | 1 310,3 → 921,2 |
| Horaire | Île-de-France | 628,7 | 103,5 | 68,750 → 97,917 | 1 985,3 → 3 293,6 | 4 008,4 → 3 297,8 |
| Horaire | Occitanie | 128,6 | 19,6 | 75,000 → 97,917 | 484,0 → 641,6 | 902,5 → 643,2 |
| Différé | Distribution hors Teréga | 2 079,7 | 240,0 | 95,833 → 100,000 | 12 234,7 → 22 865,8 | 13 080,3 → 22 865,8 |
| Différé | Distribution Teréga | 118,6 | −19,5 | 93,750 → 100,000 | 1 089,2 → 1 939,2 | 1 197,6 → 1 939,2 |
| Différé | Île-de-France | 895,2 | 110,3 | 87,500 → 100,000 | 3 589,8 → 7 079,1 | 4 300,8 → 7 079,1 |
| Différé | Occitanie | 107,7 | −28,9 | 91,667 → 100,000 | 698,2 → 1 361,2 | 850,3 → 1 361,2 |

## Traçabilité de la relecture du 17 décembre 2026

1. Le [manifeste initial](freeze26.sha256) identifie les dix fichiers gelés avant acquisition. Le [manifeste des trois nouveaux exports](new26.sha256) complète les [sources de 2023 à 2025](sources.json). Les exports, les prévisions horaires et les fichiers de calcul restent hors dépôt.
2. Le lecteur initial s’arrête avec le **code 2** le 3 mai à 16 h UTC sur la distribution en Île-de-France. Son addition intermédiaire décale l’échelle d’un flottant. L’échec initial reste consigné.
3. Le [complément d’arrondi](arrondi26.md) décrit le correctif appliqué après ouverture des résultats à une copie du seul lecteur. Le fichier des prévisions et celui des scores ont conservé leurs empreintes avant et après lecture. La copie a vérifié les 72 960 émissions, dont 72 480 paires, et retrouvé les motifs de refus des dix cas. Son **code 1** correspond au refus scientifique. Il n’y a eu ni nouvel ajustement du modèle ni modification des seuils.

| Pièce | SHA-256 |
| --- | --- |
| Manifeste du gel | `a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb` |
| Manifeste 2026 | `de057f81e73c29821ee56e44ed952e59d097183e915755fcb182e4def63d4947` |
| Prédictions compressées | `9c8000d2a4b8cba5021d41ec21172f3dbda43533f7e5a4dffb33435f59ddedfe` |
| Scores JSON | `74287495551ebaf79923ce14bbaef379c4a0bcc1111991703c41d94dca174f8e` |
| Lecteur après correction | `b217341600afa4aa51324fb5ba58a62b408a3aa1cc0e33061f18eed21e49e04e` |
| Rapport de relecture | `4a0b41550b470b510cc13a042c27e333e8c1bcbf51361d720c15912f68fdacb5` |

### Reproduire sans modifier le gel

Le protocole initial conserve ses commandes historiques pour préserver le gel. L’essai rapporté a utilisé Python 3.12.3 sous quota partagé d’un CPU, sans affinité imposée. Employer ce même environnement et le [budget CPU partagé](../cpu-budget.md). Depuis la racine du dépôt, définir `HIST` et `NEW` avec les répertoires absolus distincts des trois exports historiques et des trois exports de 2026. Choisir un chemin absolu neuf `PROOF` hors dépôt.

```bash
set -eu
S=scripts/forecast-d03
D=docs/testing/forecast-d03
AJOUT="$PWD"
echo "a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb  $D/freeze26.sha256" | sha256sum -c
sha256sum -c "$D/freeze26.sha256"
(cd "$NEW" && sha256sum -c "$AJOUT/$D/new26.sha256")
python3 -B -m unittest discover -s "$S" -p test_forecast26.py
mkdir "$PROOF"
cp "$D/new26.sha256" "$PROOF/"
python3 -B "$S/evaluate26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run"
code=0
python3 -B "$S/audit26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$PROOF/rapport26.md" 2> "$PROOF/lecture26.log" || code=$?
echo "$code" > "$PROOF/status"
test "$code" = 2
grep -F 'distribution-idf 2026-05-03T16:00:00+00:00 diffère sur scale_mwh' "$PROOF/lecture26.log"
```

Poursuivre avec la [relecture séparée](arrondi26.md#relecture-séparée) en conservant les mêmes chemins. Comparer les empreintes des fichiers obtenus au tableau ci-dessus. La recette D10 historique reste attachée à la campagne 2025.
