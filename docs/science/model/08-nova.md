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

## Capacité d’une sortie

La fraction multiplie les deux bornes de soutirage de la seule sortie étudiée. L’utilisateur fixe la fraction maximale, la résolution et le budget. Chaque évaluation garde son verdict. Le modèle d’encadrement suppose que la faisabilité décroît avec la fraction. Un intervalle ne se ferme qu’entre une fraction rejouée avec succès et une fraction plus élevée dont l’impossibilité est démontrée. Un essai local sans témoin laisse l’intervalle ouvert. Si une fraction possible est observée au-dessus d’une fraction prouvée impossible, le rapport donne les deux observations et signale la non-monotonie. L’échantillonnage fini ne garantit pas la monotonie entre deux essais.

## Indisponibilité d’un ouvrage

Le catalogue couvre conduites, vannes, clapets, régulateurs, stations, machines individuelles et entrées. Chaque étude utilise une copie indépendante du réseau. Une machine indisponible exclut les configurations où elle figure. Les choix discrets de l'étude qui portent sur l'ouvrage retiré (interrupteur d'une alternative) sont écartés pour ce cas : une alternative qui ne citait que lui disparaît, une autre garde ses autres interrupteurs, un groupe vide disparaît. Sans cela l'énumération refuserait tout le cas comme incompatible avant d'examiner une configuration. Les choix écartés sont listés dans les diagnostics d'un verdict `NotFound` du cas. Le mode à commandes fixes conserve les consignes disponibles. Le mode réajustable permet une nouvelle recherche sur les commandes déclarées. Si l’entrée de référence devient indisponible et qu’un autre point reste alimenté, une frontière de vérification de remplacement doit être désignée explicitement.

Une composante sans injection positive possible et avec soutirage obligatoire est un îlot non alimenté, même en autorisant le passage du gaz dans les deux sens sur toutes ses liaisons disponibles. Le bilan massique global fournit une autre preuve suffisante si la somme des injections maximales reste négative au-delà des tolérances cumulées. Un excès minimal d’injection ne sert de preuve qu’en l’absence de consommateur de gaz combustible potentiel. Les marges intègrent l’arrondi de la somme.

Les [témoins historiques A-M28 et A-M29](../validation/diagnostics/nova-bounds/45037d4-capacity-and-contingency.patch) reproduisent sur une ligne synthétique l’omission de la conduite du catalogue et un débit de 10 Nm³/s accepté malgré sa limite à 4 Nm³/s. Le test v2 `nova_verify` compare l’ordre et le résultat des indisponibilités sur un et quatre fils. Il vérifie aussi la capacité d’une ligne plafonnée à 4 kg/s pour une nomination de 10 kg/s.

## Recherche locale et certification

Le premier départ utilise le calcul stationnaire aux commandes initiales lorsqu’il converge. Le programme non linéaire traite les injections de toutes les frontières, y compris celle qui servira au rejeu. Sa première phase réduit les violations normalisées. La seconde optimise la puissance d’arbre ou la consommation de combustible. Le point de la première phase reste disponible si la seconde ne fournit pas de point admissible. Le rapport conserve les bornes demandées, la graine, les budgets de recherche et le statut numérique de la seconde phase. Un débit honoré provient d’un rejeu vérifié. Les débits du meilleur point de phase 1 restent des débits candidats.

Les dérivées du modèle d’optimisation sont obtenues par différentiation des équations du gaz parfait ou d’un interpolant de l’équation d’état. La grille, les fractions sources et l’empreinte des commandes permettent de distinguer ce calcul du rejeu en équation d’état directe. Le gaz, sa composition, sa température et les contraintes de la nomination sont identiques aux deux étapes. Les complémentarités physiques restantes (clapets) sont relaxées en `a·b ≤ τ` : τ décroît par paliers (de 1e-3 vers une valeur finale égale au carré de la tolérance d'acceptation, atteinte en dernier) et chaque palier repart du point du précédent. Le point de recherche n'est retenu que si les facteurs `a` et `b` ne sont violés que de la tolérance d'acceptation au plus et si chaque produit respecte son propre palier, à la tolérance de contrainte du solveur près. Le différentiel de pression maximal d'une vanne fermée est une contrainte du programme (assouplie en phase 1 comme les bornes voisines), puisque le rejeu le contrôle aussi. Un candidat refusé au rejeu fournit un résultat `NotFound`. Le rapport de phase 1 conserve, lorsqu’ils sont disponibles, les pressions, les débits, les injections, les commandes et les plus grandes violations du meilleur point visité. Ces valeurs orientent l’examen du calcul. Seule une contradiction indépendante portant sur la topologie ou sur le bilan autorise le verdict `Infeasible`.

## API et référence de recherche

Le contrat v2 permet une nomination SI saisie, une nomination identifiée par son ID interne ou un fichier GasLib `.scn` fourni avec sa pression atmosphérique. Le facteur `outlet_flow_multiplier` s’applique aux seules bornes négatives de débit des sorties. Les injections et les bornes de pression conservent leurs valeurs.

`verification_initial_pressure_pa_abs` initialise la recherche. `verification_fixed_pressure_pa_abs` établit une contrainte d’égalité pour la pression du nœud de référence, sous réserve de compatibilité avec les bornes déclarées. Une solution candidate est rejouée avec sa pression calculée. Les trois nominations du catalogue GasLib-11 utilisent le profil publié de 6 MPa absolus à `entry01` et, en l’absence de commandes de station transmises, les commandes de démarrage de la fiche de station. Le rapport indique la provenance des deux choix. [Cas GasLib-11](../validation/nominations/) · [Fiche des stations](../validation/stations/gaslib11-service.json)

L’optimisation non idéale utilise un interpolant de la même composition. La grille par défaut comprend 121 pressions, de 100 000 à 25 000 000 Pa absolus, à la température de la fermeture. Une étude peut déclarer des bornes de pression et de température adaptées. Le domaine thermique facultatif comprend 33 nœuds. Le rejeu utilise l’équation d’état directe. Le gaz parfait fournit ses dérivées exactes sans interpolant. [Contrat OpenAPI v2](../../contracts/openapi-v2.yaml)
