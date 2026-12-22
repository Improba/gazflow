# R05, retard des mesures et du repli

Protocole du 22 décembre 2026 établi avant les nouveaux calculs. Les
[contacts sans repli](../regulation46/README.md) et les
[seize premières secondes sans délai](../regulation47/README.md) sont connus.

Garder les paramètres A et B du [banc](../regulation42/criteres.md).
Le régulateur reçoit en continu la pression exacte de cuve avec un retard
constant m. Il applique chaque ordre à réception. Indépendamment, le
soutirage revient instantanément à 3 kg/s à la date prescrite plus b.
Les deux retards sont parallèles. Ils ne s'additionnent pas.

* Tester m = b de 0 à 400 ms par pas de 50 ms, puis 450 ms. Isoler
  chaque retard à 200 et 400 ms avec l'autre nul. Garder les deux
  scénarios, y compris les refus. Ne pas supposer la monotonie en délai.
* Juger le service à 16, 20 puis 24 s. Vérifier la marge minimale de
  stock entre les nœuds, les limites des ports, le régime critique et
  les courses. Donner la masse due avec le supplément de pointe et
  l'arrivée possible de la deuxième ouverture. Si la livraison est
  impossible, situer la première contrainte et ne plus créditer de masse.
  Distinguer une impossibilité prouvée d'un intervalle trop large.
* Utiliser les caractéristiques avec arrondi extérieur du banc continu,
  sans date de commande imposée. Grille à 20 subdivisions par seconde de
  coordonnée caractéristique. Refaire à 40 les cas ambigus et les deux
  témoins sans retard. Vérifier le recouvrement des résultats communs
  et la cohérence avec les campagnes 46 et 47. Viser un intervalle de
  premier contact inférieur à 50 ms. Conserver les cas non résolus.
* Contrôler séparément le décalage des ordres et les réflexions par
  une solution sans frottement. Donner une borne d'impossibilité du
  repli tardif valable aussi hors de la grille des retards. Ne pas
  extrapoler le service aux délais intermédiaires ni au-delà de 24 s.
