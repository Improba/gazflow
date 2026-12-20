# D03 · Correction horaire d’un changement de niveau

**Résultat de développement sur le profil synthétique R12.** Un décalage de ±2 kg/s pendant 24 h laisse trois heures d’erreur à son apparition et trois à sa disparition. Pour une pointe de trois heures, la correction arrive après la pointe et double l’erreur journalière du calendrier D03. Ces cas examinés ne qualifient ni la méthode ni ses intervalles. La sélection D03, ses protocoles et ses valeurs par défaut restent inchangés.

[Résultats sur 15 scénarios réservés](variation-reserve/resultats.md) · [Confrontation aux séries ODRÉ](variation-odre.md)

## Calcul à chaque émission

Le [module isolé](../../../scripts/forecast-d03/variation.py) produit une `Prediction` pour l’heure qui commence à l’émission UTC. Il accepte des mesures horaires non négatives, finies, uniques, reçues au plus tôt à la fin de leur créneau. Une heure civile répétée dans les mesures est refusée comme dans D03. Les dates civiles suivent Europe/Paris pour cet essai.

1. À l’instant t, seules les réceptions au plus tard à t sont jointes. Le profil brut est la médiane des mesures à la même heure civile sur les 56 jours précédents, tous types de jours réunis. En dessous de six mesures, la prévision est absente.
2. Pour une cible antérieure s, l’écart est la mesure reçue moins le profil brut conservé lors de l’émission s. Une cible sans profil émis ne fournit aucun écart. Parmi les huit heures UTC précédant t, on retient les trois écarts disponibles les plus récents par heure de cible. Leur médiane s’ajoute au profil de t, avec plancher à zéro. Avec moins de trois écarts, on garde le profil brut. Une ancienne mesure reçue tard ne rajeunit donc pas la correction.
3. Le rayon D03 est recalculé sur les erreurs absolues de la variante corrigée, après réception effective de chaque cible. Sur les 60 derniers jours, il faut au moins 48 erreurs, avec rang ⌈0,90 × (n + 1)⌉. La borne basse est limitée à zéro. Le dernier horodatage d’entrée du point et celui de calibration sont conservés séparément.

Les valeurs numériques des paramètres viennent du [plan D03](evaluation-plan.json). Le rôle des huit heures change. Elles bornent ici l’âge des écarts, alors que le calendrier D03 considère les huit dernières mesures connues. Le profil commun à tous les jours peut confondre passage en week-end et changement de niveau.

## Mesures sur les heures comparables

Le [banc R12](../observation-prevision-r12.md) commence le 1er décembre 2024. Les mesures horaires arrivent deux heures après le début du créneau. J désigne le 1er janvier 2025, première des sept journées comparées. Le profil périodique inchangé est retrouvé exactement par la variante sur les 168 heures. Le tableau donne l’erreur absolue moyenne en kg/s pour un décalage de +2 ou de −2 kg/s limité à J. Les deux signes donnent les mêmes erreurs absolues.

| Méthode | J, 24 h | J+1, 24 h | J+2 à J+6, 120 h | Couverture J puis J+1 |
|---|---:|---:|---:|---:|
| Même heure la veille, référence retenue sur R12 | 2 | 2 | 0 | 0/24 puis 0/24 |
| Même heure la semaine précédente | 2 | 0 | 0 | 0/24 puis 24/24 |
| Calendrier D03 avec résidus | 0,4583 | 0,4583 | 0 | 18/24 puis 18/24 |
| Variante | 0,25 | 0,25 | 0 | 21/24 puis 21/24 |

Pour la hausse, le biais de la variante, prévision moins mesure, vaut −0,25 kg/s à J et +0,25 à J+1. Les signes s’inversent pour la baisse. La première mesure décalée arrive à 02 h. À 03 h, deux des trois derniers écarts ont changé de niveau, ce qui déplace la médiane. La même inertie subsiste au retour. La largeur des intervalles est nulle sur ce signal déterministe. Une couverture de 87,5 % aux deux transitions reste sous la cible de 90 %. Le suivi s’arrête avant un éventuel écho à J+7.

## Limites maintenues dans les tests

- **Pointe de +2 kg/s de minuit à 03 h.** Sur J, la variante manque les trois premières heures et surestime les trois suivantes. Sa MAE atteint 0,50 kg/s contre 0,25 pour le calendrier. Le biais nul masque ces deux erreurs. Les deux méthodes retrouvent une MAE nulle à J+1 et sur les cinq jours suivants.
- **Réception 24 h après la fin de la journée civile.** Pour une hausse limitée à J, aucune mesure du choc n’arrive avant J+2. Variante et calendrier manquent les 24 heures de J, avec une MAE de 2 kg/s, puis retrouvent une MAE nulle à J+1. De J+2 à J+6, la MAE vaut zéro pour la variante et 0,40 pour le calendrier. La référence de la veille ne dispose d’aucune cible comparable avec ce délai.
- **Causalité.** Une mesure de J est retardée au-delà de 03 h. Supprimer toutes les mesures encore indisponibles ou modifier leurs valeurs et inverser l’ordre des lignes laisse le préfixe complet jusqu’à 03 h inclus inchangé, bornes et horodatages compris. Un essai distinct à fenêtre courte vérifie le rang du rayon sur les erreurs corrigées déjà reçues.

## Reproduction légère

Depuis la racine du projet, exécuter les huit tests puis afficher les métriques par fenêtre. Les séries sont générées en mémoire. Aucun fichier ODRÉ ni réglage de sélection n’est lu.

```sh
python3 -B -m unittest discover -s scripts/forecast-d03 -p test_variation.py
PYTHONPATH=scripts/forecast-d03 python3 -B - <<'PY'
from test_variation import compare, series
for case in [(2,), (-2,), (2, 3), (2, 24, "sensitivity")]:
    print(case, compare(series(*case)))
PY
```
