# Comparaison numérique sur une conduite de 122 km

Protocole fixé avant le premier calcul GazFlow, après examen du code, des
entrées et des premières sorties publiques. Comparaison de développement
entre solveurs, sans mesure de terrain. Le [cas GasTranSim](https://github.com/kaarthiksundar/GasTranSim.jl/tree/3b638762e4b43992e4df5ce744aaa87f14221080/examples/data/yamal-europe)
porte le nom de Yamal. Ne pas l’interpréter comme un réseau opérationnel.
L’entrée à 8,4 MPa dépasse elle-même la borne descriptive de 6 MPa.

* Repartir de l’instantané 0 à 1 440 s, après la mise en charge. Conserver
  les 122 couples pression et débit, orientés de 1 vers 2. Ne pas lisser
  les écarts initiaux. Pour le raffinement spatial, insérer la moyenne
  arithmétique entre chaque couple de points consécutifs.
* Gaz parfait isotherme, 285,11 K, constante spécifique
  8,314 / (0,02896 × 0,6) J/(kg K). Conduite horizontale, diamètre 1,422 m,
  facteur de Darcy constant 0,03, inertie sans convection. Les paramètres
  exécutables priment sur les commentaires du lanceur. Rampe linéaire de
  400 à 600 kg/s de 6 h à 7 h, retour de 15 h à 16 h. Aucun étalonnage.
* Intégrer par TR-BDF2 à 121 mailles et pas imposés de 20, 10 et 5 s,
  puis à 242 mailles et 5 s. Observer les 59 instantanés suivants sans
  interpolation, y compris les conditions imposées. Les instants publiés
  sont ramenés au multiple de 1 440 s si l’écart est inférieur à 1 ms.
  Le débit de sortie publié au milieu de la seconde peut différer de
  la valeur de fin de pas de 0,028 kg/s en rampe. Ne pas le décaler.
* Comparer séparément les 7 198 pressions absolues et 7 198 débits signés
  par essai, sans remplacer les grandes erreurs par des moyennes. Rapporter
  la moyenne absolue, le maximum, sa date et son emplacement.
  Exiger des écarts maximaux au plus de 10 kPa (0,1 bar) et 2 kg/s
  (0,5 % du débit de base) pour ce témoin. Exiger un bilan cumulé inférieur
  à 0,001 kg en valeur absolue à tous les pas, aucun rejet et aucune
  réduction. Limiter l’écart entre les deux derniers pas temporels à
  2,5 kPa et 0,5 kg/s, de même entre les deux maillages à pas fin.
  Aucun de ces seuils n’est une tolérance d’exploitation.
