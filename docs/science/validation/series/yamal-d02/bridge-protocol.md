# D02 · Reprise après perte du débit de frontière

L’[essai de quatre rampes](holdout.md) échoue après une perte complète
des débitmètres. Le maintien de la dernière consigne durant la lacune
modifie le stock. La [variante](bridge.py) ajuste uniquement le débit
terminal d’une rampe affine sur la durée du paquet manquant. Elle résout
par trois pas de Gauss-Newton les écarts de variation de deux pressions,
aux positions 81 et 121. L’entrée reste la pression amont observée.
La voie 40 est écartée pour cette correction sans redondance de débit.
Si les pressions requises manquent au début de l’intervalle, conserver
le maintien et son refus. Aucun débit estimé durant la lacune n’est publié.

Conserver le premier échec. Évaluer la variante sur les mêmes observations
en développement, puis sur une seconde trajectoire inconnue à la conception,
option `--recovery`. Elle comprend notamment une rampe de soutirage croissante
pendant la coupure, au lieu de la rampe décroissante du premier essai.
Conserver les mêmes erreurs de mesure pour isoler l’effet de la charge.
Employer la procédure de [notation](holdout.md) avec `bridge.py` en lieu
et place de `propagate.py` pour la seule étape de prévision. Vérifier
séparément les empreintes des deux programmes et du générateur.
Les 59 dates, masques, refus, critères, cibles et le comparateur restent
inchangés. Conserver tous les résultats quel que soit le verdict.
La comparaison sur états synthétiques ne vérifie ni les lectures de
terrain ni les incertitudes d’une autre conduite.
