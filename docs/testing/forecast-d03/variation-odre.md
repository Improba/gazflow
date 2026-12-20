# D03 · La correction de niveau résiste-t-elle aux pointes réelles ?

**La conserver au stade expérimental.** L’erreur absolue moyenne baisse
sur cinq des dix comparaisons. En pointe elle augmente dans neuf cas.
Seule la distribution en Île-de-France avec réception rapide s’améliore
sur les deux mesures. La sélection des méthodes reste inchangée.

La [réserve synthétique](variation-reserve/resultats.md) donne un autre
résultat. La correction suit bien les décalages de plusieurs heures, avec
un risque de prolonger les pointes brèves. Les profils construits à la
main ne représentent pas la diversité des consommations publiées.

## Comparaisons heure par heure

Les nombres sont des erreurs absolues moyennes en MWh PCS par créneau d’une
heure. Plus le chiffre est petit, meilleure est la prévision. Chaque ligne
comprend 7 248 heures comparables sur les 7 296 heures de janvier à octobre
2026 inclus. Les pointes sont le sous-ensemble où la valeur réelle atteint
ou dépasse le 95e centile fixé sur les valeurs de 2024 reçues au premier
minuit de 2025. Les deux calendriers peuvent donc avoir des seuils distincts.

<!-- chiffres:demande -->
| Réception | Série | Pointes | MAE réf. | MAE variante | En pointe réf. | En pointe variante |
|---|---|---:|---:|---:|---:|---:|
| Rapide | Distribution NaTran | 202 | 1655,57 | 1413,32 | 1852,59 | 1954,98 |
| Rapide | Distribution Teréga | 255 | 170,84 | 147,95 | 231,44 | 255,37 |
| Rapide | Île-de-France | 212 | 440,06 | 350,22 | 698,99 | 599,59 |
| Rapide | Occitanie | 268 | 113,71 | 100,98 | 154,64 | 179,91 |
| Rapide | Centrales NaTran | 303 | 916,55 | 1095,67 | 1121,29 | 1750,93 |
| Tardive | Distribution NaTran | 211 | 2610,21 | 5688,30 | 5279,57 | 15435,73 |
| Tardive | Distribution Teréga | 266 | 252,55 | 479,39 | 578,66 | 1647,12 |
| Tardive | Île-de-France | 228 | 723,04 | 1386,79 | 1705,70 | 4590,09 |
| Tardive | Occitanie | 280 | 165,97 | 333,26 | 408,44 | 1106,24 |
| Tardive | Centrales NaTran | 303 | 2353,93 | 1950,97 | 3846,16 | 7045,83 |
<!-- fin:demande -->

Le scénario rapide place la réception deux heures après le début du
créneau. Le scénario tardif la place 24 h après la fin de la ligne
journalière. Les dates réelles de disponibilité sont inconnues. Dans ce
second cas, la [variante](variation.md) ne reçoit aucun des trois écarts
récents requis dans sa fenêtre de huit heures. Elle utilise donc son
profil brut sans correction. Les réseaux de distribution et les régions
se recouvrent, les dix lignes ne sont pas dix essais indépendants.

La référence est celle du [plan D03-26](plan26.json), fixée avant
l’examen de 2026 à partir de la sélection de 2024. C’est le calendrier
avec correction récente pour les quatre séries de distribution et la
persistance pour les centrales. Les diagnostics d’intervalle utilisent
les bornes originales de chaque méthode, avec la cible nominale de 90 %.
Le [rapport complet](variation-odre.json) donne aussi le biais, la largeur,
la couverture et le score de Winkler pour chaque sous-ensemble.

## Traçabilité

Cette analyse rétrospective réutilise des consommations **déjà examinées**.
Les prévisions de référence viennent de l’archive vérifiée du
[protocole 2026](resultats26.md). Les six exports et le journal compressé
des prévisions sont vérifiés par empreinte. Les mesures sont celles des
[producteurs ODRÉ](README.md), dans les trois jeux indiqués par le
[manifeste](sources.json). Les cibles incomplètes ou ambiguës restent
absentes. Le [lecteur](../../../scripts/forecast-d03/variation_odre.py)
vérifie l’égalité des heures, des réceptions et des cibles avant de
calculer les 72 480 paires. Chaque prévision doit être disponible sans
lecture ultérieure à l’émission.

Depuis la racine du dépôt, après avoir reproduit les
[prévisions D03-26](resultats26.md#reproduire-sans-modifier-le-gel)
avec les répertoires HIST, NEW et PROOF indiqués dans la procédure, lancer
la commande suivante.

```sh
python3 -B scripts/forecast-d03/variation_odre.py "$HIST" "$NEW" \
  "$PROOF/run/predictions26.csv.gz" > "$PROOF/variation-odre.json"
cmp "$PROOF/variation-odre.json" docs/testing/forecast-d03/variation-odre.json
```
