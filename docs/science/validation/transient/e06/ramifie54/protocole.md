# E06 · Calcul exploratoire à deux lèvres, plan avant simulation

L'objectif est de réunir les lois HEOS, de frottement et de paroi en
acier de [tube49](../tube49/paroi/README.md) et les échanges latéraux de
[branches50](../branches50/methode.md). On retient la pleine section et
la contre-pression de 0,10 MPa de [rupture40](../rupture40/methode.md).
L'azote ne contrôle que le témoin droit. Aucun seuil de qualification
physique ni recalage de loi à partir des mesures. Le refus E06 demeure.

1. Azote puis méthane pur à 283,15 K et 5,13 MPa absolus. Vérifier la
   table au centre des rectangles contre CoolProp 8.1.0 HEOS (écart
   relatif < 10⁻⁵ en pression et célérité et < 0,005 sur T, μ, cp et Pr).
   Vérifier la sortie sonique depuis le repos contre une intégration
   indépendante en pression sur l'isentrope (< 10⁻⁵ en pression et débit).
   Arrêter au premier dépassement de domaine, sans prolonger les lois.
2. Sur un tube droit d'azote avec acier, reprendre les 16 capteurs et
   51 dates de [l'essai 11](../tube49/mesures/README.md) et indiquer les
   erreurs absolues moyennes sur les 816 observations et les 189 après
   réflexion théorique. Conserver les erreurs du voisinage de la lèvre.
   Le même tube sans source doit tendre vers la masse rejetée par
   similitude avant réflexion. Vérifier également l'absence de changement
   de la première lèvre quand seule la seconde moitié change.
3. En méthane, opposer à stock égal un tube G de L = 61,654 m et un
   tronc D de 3L/4 avec trois dérivations aux distances L/8, 3L/8,
   5L/8 de la lèvre. Les longueurs des bras sont L/16, L/16, L/8.
   Diamètre 40,8 mm partout. Relever les débits, pressions de lèvre,
   pressions aux fonds, masses évacuées et chaleur reçue à la date
   finale de tube49 (environ 311 ms). Comparer la paroi adiabatique
   avec frottement à 16 couches d'acier, puis varier la résolution
   radiale seule (8 et 32 couches sur la grille axiale fine).
4. Maillage uniforme, 128, 256, 512 cellules par L. Raffiner espace et
   temps ensemble. Publier les écarts successifs sur les traces communes
   des deux lèvres et des fonds et les écarts de masse à l'arrêt, même
   en l'absence de convergence. Une dérivation par cellule de tronc au
   plus. Vérifier les bilans de gaz et de métal par tronçon et par côté,
   y compris l'impulsion de raccord, à 10⁻⁹ près relativement aux
   stocks initiaux (échelle d'impulsion masse initiale fois célérité).
   CFL ≤ 0,45 en comptant les faces latérales. Ni les écarts de grille
   ni l'équilibre des bilans ne prouvent la loi du té.
