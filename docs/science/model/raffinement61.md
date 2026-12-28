# Résolution du temps et des compositions sur le réseau

## Départs et sauts de commande

Dans l'API Rust du noyau, `TransientConfig::post_jump` est vide par
défaut. Une valeur `Some(PostJump { span_s: 300., max_seconds: 18.75 })`
borne le pas au départ puis à chaque discontinuité de frontière reconnue
par le calendrier. Une rampe continue ne redéclenche pas ce traitement
à chaque nœud horaire. Une nouvelle discontinuité redémarre la durée
au moment de la manœuvre effective, y compris si une condition a retardé
la commande. Une inversion spontanée de débit ne suffit pas à elle seule.

Pour un pas commençant à $t$ et un dernier démarrage à $t_0$, le plafond
s'applique lorsque $0 \leq t-t_0 < \Delta$. Le dernier pas peut donc se
terminer après la fin de la fenêtre. La loi n'ajoute pas d'arrêt physique.
Le minimum des plafonds actifs s'applique. Le solveur anticipe aussi le
prochain saut daté pour respecter le rapport maximal de deux pas
successifs au redémarrage. Un plancher de stabilité incompatible peut
empêcher le calcul. Un intervalle événementiel non résolu interdit de
qualifier la date même si la simulation atteint son terme. Les études
de raffinement bornent la règle par le pas global et enregistrent cette
option dans l'empreinte des entrées.

Pour imposer des dates précises, `maneuver_windows(duration_s, events,
span_s, max_seconds)` produit des fenêtres à placer dans `step_windows`.
La fonction inclut le départ, fusionne les recouvrements et tronque les
fenêtres en fin d'étude. Les limites des fenêtres deviennent des arrêts
obligatoires. Le calendrier impose toujours les autres dates de manœuvre.
Le [réseau en Y](../validation/transient/independant66/README.md)
illustre la différence entre le départ d'un front et son passage aux
capteurs.

## Choix initial des classes de composition

`ParcelRefinement::from_stationary(network, initial, outlet_count,
horizon_s, subdivisions)` s'applique à un départ permanent muni de ses
colonnes de transport. Les conduites à débit non nul sont classées par
$|p_{amont}-p_{aval}|\,|q_m|$ décroissant, puis par identifiant.
Il s'agit d'un indicateur empirique. Il n'a pas la dimension d'une
puissance et ne donne aucune borne d'erreur.

Les extrémités aval des premières conduites servent d'origines à un
parcours à rebours. La durée de traversée vaut la masse initiale divisée
par le débit massique absolu. Les organes sans stockage prennent un
temps nul. L'algorithme de Dijkstra conserve la plus petite durée
d'accès à chaque nœud. Toute conduite dont la sortie atteint une origine
en moins de `horizon_s` est retenue en entier. Les liaisons à débit nul
sont exclues. Une sélection vide donne `Ok(None)`. Le banc prend 1 %
du nombre de colonnes arrondi au supérieur, 24 h et dix subdivisions.

La sélection reste fixe au cours de la journée. Des inversions tardives,
l'ouverture d'une vanne initialement fermée ou une arrivée de gaz très
différent peuvent la rendre inadaptée. L'étude doit vérifier séparément
la sensibilité au regroupement à grille donnée et la sensibilité au
temps à classes données. Voir le [banc GasLib-4197](../validation/transient/c05/calcul66/README.md).

Ces réglages sont accessibles depuis le noyau Rust et les lanceurs de
validation. Aucun profil de l'interface d'étude ne les active implicitement.
