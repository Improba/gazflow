# R21 · Protocole de lecture des retours

Les [premières lectures](../te46/README.md), les trois figures entières
et les prédictions acoustiques sans pertes sont connues. Fixer les règles
suivantes avant la nouvelle extraction numérique et le calcul dissipatif.
Il s’agit de discrimination exploratoire, sans seuil de qualification.

1. Reprendre le cadrage, les états et les longueurs de te46. Calculer tous
   les trajets jusqu’à 70 ms. Garder la chambre rigide dans les trois
   montages. Traiter les bouts aval ouverts à pression constante ou
   fermés à débit nul. Comparer l’acoustique sans pertes à la correction
   thermovisqueuse de [ondes45](../ondes45/methode.md) appliquée à chaque
   trajet, avec le diamètre de calcul de la reprise de 2019 (10 mm),
   puis deux fois ce diamètre en sensibilité. Aucune estimation sur courbe.
2. Isoler l’effet du premier retour du bras 4 en retranchant l’ouvert
   (figure 6) du fermé (figure 7), **sans recaler les axes**. Avant les
   autres retours des sorties, seul le bout 4 distingue les calculs.
   Les deux tracés par panneau imposent un intervalle par colonne.
   À chaque centième de ms, considérer toutes les marques à ±2 pixels
   horizontalement et élargir de 2 pixels verticalement. Former les
   différences extrêmes. Dans la fenêtre de −1 à +1 ms autour de l’arrivée
   géométrique, relever le premier passage possible puis le premier passage
   certain au-dessus de la moitié du contraste idéal. Signaler une absence
   de passage ou un passage dès le bord. Comparer les amplitudes de +0,8 à
   +1,5 ms (avant l’écho suivant du bras 4 au raccord pour les tubes 1 à 3,
   avant celui au capteur 4 pour ce tube). Refaire avec 1 et 3 pixels.
   Ce contrôle mélange mesures et simulation publiée, pas de chronométrage
   expérimental attribuable à une voie individuelle.
3. Séparer les marques sans contact à huit voisins avec le trait continu.
   Prendre toutes les boîtes de composantes isolées de 20 à 65 ms, à
   l’intérieur de ±10 kPa (hors libellés), sur les onze voies. Ne pas
   confondre une marque et un échantillon de mesure. Rapporter l’écart
   absolu moyen au centre des boîtes et la distance moyenne entre
   intervalles en élargissant la boîte de deux pixels dans les deux axes.
   Distinguer 20 à 40 et 40 à 65 ms. Montrer la sensibilité à une vitesse
   commune de 330 et 355 m/s, comme pour les fonds de ondes45, sans
   choisir de célérité après lecture. La sélection est biaisée vers les
   écarts au calcul publié.
4. Contrôler la conservation au nœud, les signes et les temps géométriques,
   les conditions aux limites et la causalité. Sur les deux détentes
   d’air de [ondes46](../ondes46/README.md), contrôler les séries calculées
   par rapport à la solution indépendante en fréquence et comparer aussi
   les intervalles entre creux aux [lectures](../ondes45/fonds.py).

## Erratum de cadrage et complément sur les fonds

La première extraction de 856 boîtes incluait des fragments de lettres
et les soulignements de 108 pixels de cinq légendes. Après ce constat,
abaisser le plafond de +10 à +7,5 kPa pour toutes les marques tardives.
Ce changement élimine 14 boîtes. Vérifier l’absence de trait sur ces deux
bords en pression et l’existence d’un chemin de gauche à droite en huit
voisins. Le contraste précoce est en dehors des légendes et reste inchangé.

Les deux courbes de chaque oscillogramme japonais se lisent sur un
quadrillage commun. Avant le calcul par trajets sur ces réseaux, ajouter
le décalage entre les creux homologues de P3 et P2 dans le repère du
quadrillage, sous hypothèse de synchronisme. Les événements et les
fenêtres sont ceux de ondes46, y compris les bords. Propager les marges
de ±5 pixels sur les creux et de ±2 pixels sur chaque ligne de grille.
Ce complément ne modifie ni les séries ni le choix des cycles.
