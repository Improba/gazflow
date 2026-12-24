# D02 · Préserver l’incertitude quand les manomètres divergent

Le module optionnel [`conflict_window`](../../../back/crates/gazflow-study/src/conflict_window.rs) combine deux résultats de l’[estimateur de conduite](12-offline-estimation.md). Il concerne le rejeu hors ligne sur un seul tronçon quasi stationnaire. La méthode historique, le calcul sur réseau et l’appel d’origine dans D04 restent inchangés.

## Origine de l’écart

Sur le profil de développement R12, la sonde médiane présente un biais depuis la minute 2 160. Lorsque le débit manque aux minutes 2 300 et 2 301, seule la pression d’entrée est directement utilisable. On ne peut plus ramener la sonde médiane à l’amont pour vérifier son accord avec la sonde d’entrée. L’estimateur conserve la mesure amont et laisse l’aval indéterminé.

Au retour du débit, la discordance élargit l’intervalle des nouvelles pressions reconstruites. La régression temporelle pondère chacune par l’inverse du carré de son échelle d’incertitude. Les deux anciennes mesures isolées peuvent donc imposer une pente très sensible au bruit. À la minute 2 304, la pression est fraîche et le conflit signalé. La fenêtre historique donne une erreur aval de 307,959 Pa pour une demi-largeur nominale de 695,665 Pa (700,593 Pa depuis la correction des degrés de liberté du résidu de fenêtre, voir plus bas). L’intervalle contient la cible mais l’erreur dépasse le plafond de 300 Pa.

## Règle de décision

À l’instant du rejeu, la fonction `conflict_window::estimate` demande d’abord l’estimation ordinaire. Une fenêtre avec pression fraîche et alerte de conflit déclenche aussi le calcul instantané sur les mêmes lectures déjà reçues. La fonction retient cet instantané si les trois conditions suivantes sont réunies.

1. L’instantané confirme un conflit actuel entre les sondes.
2. Les deux méthodes fournissent la pression amont et ont le même statut de disponibilité à l’aval.
3. La demi-largeur nominale amont de la fenêtre est strictement inférieure à celle de l’instantané.

Cette règle conserve l’incertitude due à la discordance actuelle. Elle reprend ensemble la pression amont, sa propagation hydraulique à l’aval et les intervalles de l’instantané. Le champ `method` indique `Snapshot` et les diagnostics des deux méthodes sont réunis. Dans tous les autres cas, la fonction restitue le résultat initial à l’identique. Elle ne modifie ni le délai de fraîcheur, ni le support temporel, ni le calage. Elle n’utilise aucun paramètre de période, date d’incident, graine ou état caché.

## Vérification de développement

Le [test comparatif](../../../back/crates/gazflow-study/tests/r12_periodic_fallback.rs) conserve la [recette D02](../../testing/estimation-d02.md) sur le [profil R12](../../testing/observation-prevision-r12.md) de phase 173 min et de graine 913. Les 4 200 décisions suivent les 120 minutes de calage. Six replis ont lieu aux minutes 2 160 à 2 162 et 2 302 à 2 304.

| Mesure aval | Fenêtre historique | Fenêtre avec repli |
|---|---:|---:|
| Erreur absolue moyenne sur 4 191 points communs | 35,171 Pa | 35,064 Pa |
| Erreur maximale sur 4 194 restitutions | 307,959 Pa | 125,308 Pa |
| Minute de l’erreur maximale | 2 304 | 4 022 |
| Couverture descriptive des intervalles | 100 % | 100 % |
| Demi-largeur nominale p95 | 2 707,374 Pa | 2 707,374 Pa |
| Durée p95 par appel, profil de développement Docker à deux CPU partagés | 61,495 µs | 76,881 µs |

Depuis la correction `n/(n − 2)` du carré moyen des résidus de la fenêtre (audit des études, E-09), la demi-largeur nominale p95 des deux fenêtres passe de 2 707,374 à 2 723,144 Pa (+0,58 %). La demi-largeur de la pire minute avec repli, 4 022, passe de 2 415,297 à 2 429,509 Pa (+0,59 %). Les erreurs, la couverture et les six minutes de repli restent identiques. Sur les cinq réserves rejouées, la demi-largeur p95 augmente de +0,53 à +0,78 % et les minutes de repli sont inchangées. Le tableau conserve les valeurs de la vérification initiale.

Le repli s’appuie sur le drapeau de conflit de la fenêtre. Ce drapeau compare chaque paire de sondes à 4σ à chaque ancrage, sans correction pour le nombre de comparaisons. Sur une fenêtre longue à cadence rapide, il peut donc se lever sans défaut réel (voir la [conduite unique](12-offline-estimation.md#observabilité-et-estimation)). Le repli reste alors sans effet, sauf si l’instantané courant confirme aussi le conflit.

Le maintien du dernier résultat instantané donne 110,277 Pa d’erreur absolue moyenne sur l’intersection. L’estimation instantanée seule atteint 38,018 Pa sur cette intersection et 116,748 Pa de maximum sur ses 4 192 restitutions. Les deux fenêtres signalent les 2 158 conflits attendus sous biais et publient les deux premières minutes de perte des pressions avec indication d’ancienneté. Les quatre suivantes et les deux instants sans débit restent sans estimation aval. Les temps proviennent d’une même exécution et excluent la gestion du rejeu. Le coût supplémentaire inclut la seconde estimation quand le contrôle est nécessaire.

Un test distinct remplace toutes les valeurs par une rampe de pression à débit nul, au pas de 50 s. Il vérifie le repli après perte de débit, la conservation de l’alerte sur une mesure passée suspecte et l’absence de changement lors d’une pression ancienne ou d’un conflit durable dont la fenêtre conserve déjà l’incertitude.

La règle a été conçue après examen de l’échec de développement. Ces résultats ne mesurent donc pas sa généralisation. La réussite du contrôle historique confirme la reproduction de l’échec. Le candidat doit satisfaire séparément les seuils sur chaque nouvelle réalisation. La règle ne désigne pas le capteur fautif, ne garantit pas la couverture nominale et peut accroître le bruit de l’estimation si l’instantané est moins précis. Une validation sur réseau instrumenté reste ouverte.
