# Transposition spatiale, essai N₂ 11

Choix exploratoires fixés avant extraction des nouveaux passages. Les extrema
de l’audit et les résultats sur PT201 à PT205 sont déjà connus. Les nouvelles
voies appartiennent au même essai. Aucun seuil d’acceptation physique.

* Garder les six calculs de [gaz_reel.json](../gaz_reel.json) sans ajustement.
  Lire PT201 comme origine du délai de chaque baisse et toutes les voies
  PT206 à PT216 comme cibles. Positions à 10 °C. Vérifier la concordance
  des premiers passages de PT201 avec [le premier relevé](../confrontation.json).
* Garder les cinq baisses de 2, 5, 10, 15 et 20 bar, la médiane locale
  entre −45 et −5 ms, le premier passage interpolé, les retours comptés
  séparément et la sensibilité de ±1,2 bar du [protocole initial](../protocole.md).
  Vérifier la cadence, sans filtrage ajouté. Un retour ne supprime pas le
  premier passage. Aucun calcul de vitesse par régression.
* Arrêter les mesures au dernier échantillon de tPT au plus tard à +170 ms,
  avant le premier contact calculé avec le fond (environ 175 ms ou plus).
  Pour chaque baisse, ajouter au délai maximal observable le temps calculé
  de la sortie à PT201 et vérifier que cette durée reste inférieure à L/c₀
  dans les six calculs. Cette marge ne garantit pas l’absence de réflexion
  réelle. Les délais de propagation ne supposent aucune date de rupture.
* Délai calculé égal à la différence de positions divisée par la vitesse
  du niveau. Censurer à droite tout délai supérieur à la fenêtre et toute
  observation sans franchissement. Publier les effectifs par catégorie.
  Comparer les délais plafonnés à la même durée par baisse, sur les 55 cas.
  L’écart absolu moyen ainsi obtenu est un minimum pour des délais prolongés
  au-delà de la fenêtre. Un double plafonnement apporte zéro sans confirmer
  une concordance. Donner aussi l’écart moyen absolu et l’écart signé
  (calcul moins mesure) sur les seuls couples entièrement observables.
* Propager les bornes temporelles des deux capteurs en sens opposé dans
  la différence des dates. Compter les calculs en avance même sur la borne
  basse. En l’absence du passage au seuil diminué, prendre la fin de fenêtre
  comme borne basse de la date. Les plages n’ont aucun niveau de confiance.
