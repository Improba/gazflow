# Transférer les réglages de hot_2476 sans les corriger

Comparer toutes les nominations chaudes de l’archive à hot_2476 sur les
débits normaux de toutes les entrées et sorties. Trier les vecteurs
distincts de la référence par somme croissante des différences absolues,
puis par nom. Conserver les rangs extrêmes et médian de cette liste.
La [sélection](selection.json) précède le calcul des pressions.

Conserver l’amorce du [témoin](../echelle40/README.md), les températures,
le réglage des stations, des régulateurs et des vannes, les pressions
imposées dont celle de la source 11 et les 39 modifications de limites.
La source 11 fournit l’équilibrage même si une autre source injecte plus.
Examiner sa déviation par rapport au débit demandé. Distinguer une
solution mathématique d’une situation admissible. Vérifier les pressions,
les limites de débit et le service à chaque sortie au départ.
Seule une solution conforme autorise la poursuite d’une étude recevable.

Pour un départ admissible, tester le pilotage inchangé de
[pilotage42](../pilotage42/README.md). L’évaluation reprend les seuils
antérieurs de pression, de couverture, de bilan final à 10⁻⁷ kg. Suivre la variation
finale de stock séparément. Examiner toutes les fins de pas.
Un dépassement initial suffit à écarter la journée avant intégration.
Un éventuel rejeu de diagnostic après un refus ne le lève pas.
Conserver aussi le verdict séparé des limites et décisions publiées.
