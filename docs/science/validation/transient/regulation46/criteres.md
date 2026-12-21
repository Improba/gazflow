# R05, protocole de contrôle du premier contact

Fixé le 21 décembre 2026 avant le nouveau calcul. Les résultats
[historiques](../regulation42/README.md) sont connus, y compris B.
Les deux pointes restent refusées. Aucune nouvelle réserve aveugle.

Reprendre exactement le [cas de référence](../regulation42/criteres.md)
en maintenant la pointe, d’abord A, puis B sans réajustement. Chercher
le premier ordre à 11 245 kg et le premier contact à 11 238 kg. Le modèle
continu de comparaison détecte le seuil sans retard. La grille du noyau
continue de commander depuis le dernier pas accepté.

* Résoudre sur le triangle caractéristique avant retour d’onde, jusqu’à
  6 s au plus, avec le profil de Darcy exact soustrait. Utiliser une
  arithmétique entière par intervalles, le trapèze avec reste majoré et
  une interpolation dont l’erreur est incluse. Employer 20 puis 40
  subdivisions par seconde pour les deux coordonnées caractéristiques.
* Exiger un recouvrement des deux encadrements à chaque seuil et au plus
  1 ms de largeur à 40 subdivisions pour le contact. Vérifier que le
  contact est antérieur à la première influence possible de la vanne
  et au retour de la perturbation initiale. Sinon, écarter la conclusion.
  Contrôler aussi le cas sans frottement avec la solution exponentielle.
* Comparer séparément les deux références historiques, les trois dates
  de contact B07 et les débuts de pas refusés. Inclure la demi-microseconde
  d’arrondi des contacts publiés à six décimales. N’affirmer un retard
  que si les intervalles sont disjoints.
* Mesurer la marge temporelle à la décision historique et celle en stock.
  Vérifier l’effet local d’un repli instantané à 3 kg/s. Pour la seconde
  ouverture, calculer les premières arrivées possibles à partir des ordres
  publiés et des quatre secondes de transit. Aucune extension du verdict
  de service après 16 s, aucune qualification d’un actionneur réel.
