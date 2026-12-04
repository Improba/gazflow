# Vérification d’une nomination

Une nomination fixe un débit signé ou un intervalle par frontière. L’injection est positive, le soutirage négatif, en kg/s. Les pressions sont absolues et exprimées en Pa. L’identifiant de la frontière de vérification est explicite.

## Rejeu du point

Le vérificateur reçoit les pressions et débits candidats, les commandes effectivement retenues, les bornes de nomination et la fermeture du gaz. Il impose la pression à la seule frontière désignée. Son injection est libre dans la simulation et contrôlée après convergence, comme le débit de chaque autre frontière. Une injection supplémentaire sur un nœud absent de la nomination empêche la certification.

Le calcul hydraulique redémarre du point candidat. Le vérificateur contrôle ensuite la différence de pression et de débit par rapport au point proposé, les bornes de pression et de débit des nœuds, les limites de débit des branches, les pressions maximales des conduites (y compris les points intérieurs), le différentiel des vannes et les rapports d’enveloppe des équipements. Le rapport conserve les marges signées et leurs unités. Une marge négative dépassant sa tolérance empêche de publier le point. Un point vérifié garde le résultat hydraulique complet et les débits réellement honorés.

La comparaison de pression de rejeu utilise une tolérance relative déclarée. Pour un débit proche de zéro, le seuil est la tolérance absolue en kg/s plus la tolérance relative multipliée par la valeur absolue du débit rejoué. Les tolérances sur les bornes sont explicites, en Pa et en kg/s.

## États discrets

Les groupes explicitement fournis sont parcourus par ordre de nom, et leurs alternatives dans l’ordre fourni par l’appelant. Une combinaison incompatible dans deux groupes est comptée et écartée. La première combinaison vérifiée termine la recherche. Le rapport indique combien de combinaisons le budget a permis d’examiner et si d’autres restent à examiner. Épuiser le budget ne démontre aucune impossibilité physique.

## Témoin historique

Dans `45037d4`, le test [A-M27](../validation/diagnostics/nova-bounds/45037d4.patch) impose une nomination de +5 et −15 Nm³/s face à un point à +10 et −10 Nm³/s. Le bilan agrégé imprimé est nul et la ligne de la source ne contient ni le débit de +5 demandé ni son écart de +5. Le test v2 `nova_verify` retrouve le même défaut de 5 kg/s sur sa propre ligne d’essai, refuse le point et restitue la marge et le débit honoré.
