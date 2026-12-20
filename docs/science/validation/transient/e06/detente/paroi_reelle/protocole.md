# R21 · Paroi adiabatique et gaz réel sur le premier trajet

Choix arrêtés avant simulation. Les résultats du [témoin parfait avec
frottement](../paroi/README.md) et des [ondes centrées](../trajet/README.md)
sont connus. Cette réanalyse du même essai n’est pas à l’aveugle. Aucun
ajustement ni seuil de qualification physique. Conserver le refus E06.

**Question.** Pour chacune des deux lois de gaz réel, le frottement
réduit-il à la fois l’erreur absolue moyenne plafonnée sur 55 et celle
sur les passages communs, sans dégrader les baisses de 2 et 5 bar ?
Comparer sur la grille fine à 5,13 MPa. Pour conclure favorablement,
exiger les 42 passages observés dans chaque calcul, la baisse stricte des
deux moyennes et aucune hausse de l’erreur absolue moyenne des passages
communs à chacun des deux petits niveaux. Répéter séparément à 5,23 MPa,
sans choisir une pression ou une loi a posteriori.

* Conserver la [géométrie et les conditions initiales](../paroi/protocole.md).
  Azote pur au repos à 283,15 K. Calculs séparés à 5,13 et 5,23 MPa absolus.
  Ouverture instantanée, détente isentropique locale jusqu’au rayon
  sonique à la face, contre-pression 0,1 MPa, fond fermé, sans échange
  thermique. Facteur de Darcy 0 ou 0,010 constant.
* Résoudre Euler en énergie totale, avec pression fonction de la densité
  et de l’énergie interne massique pour PR et HEOS de CoolProp 8.1.0.
  Célérité isentropique dérivée de cette pression. Interpolation bicubique
  d’Hermite sur 64 × 128 rectangles en densité et énergie. Contrôler hors
  nœuds la pression et la célérité contre les lois directes, aux fractions
  (0,5, 0,5) et (0,2, 0,8) de chaque rectangle. Exiger moins de 10⁻⁵ en
  erreur relative sur les deux grandeurs. Refaire le calcul à 512 cellules
  avec 32 × 64 rectangles et publier l’effet sur les délais.
* Conserver les trois maillages de 512, 1 024 et 2 048 cellules, les deux
  étages, Rusanov, les demi-pas exacts de freinage et le CFL maximal 0,45
  du [premier calcul](../paroi/README.md). Reconstruire par minmod la
  densité, la vitesse et l’énergie interne massique. Contrôler l’effet
  de ce changement sur les délais en gaz parfait à 5,13 MPa, avec et
  sans frottement, sur 2 048 cellules. Refuser toute extrapolation des
  tables, les états invalides et la perte du régime de sortie prévu.
* Vérifier que 171 ms précèdent le contact théorique avec le fond et
  couvrent les fenêtres comparées. Réutiliser les [55 délais](../trajet/delais.json)
  des baisses de 2, 5, 10, 15 et 20 bar depuis PT201 vers PT206 à PT216,
  les premiers passages, les censures et la sensibilité de ±1,2 bar
  [déjà définis](../trajet/protocole.md). Publier aussi le biais, les
  effectifs, les résultats par niveau sur la grille fine et la baisse
  maximale à PT212 dans la fenêtre des 20 bar.
* Pour chaque trajectoire, publier bilans de masse, quantité de mouvement,
  énergie et contributions de paroi et de frontière. Exiger un résidu
  inférieur à 10⁻¹⁰ en valeur absolue rapporté à la contribution nette des
  frontières. Comparer les 55 délais plafonnés de deux grilles successives
  et, sans frottement, à la [solution par similitude](../gaz_reel.json).
  Rapporter moyenne et maximum des écarts absolus, changements de censure,
  écarts de flux intégrés aux [références sans perte](../trajet/bilans.json)
  et défauts observés. Contrôler la détente sonique depuis le repos contre
  les pressions de référence à 1 Pa près. Les critères numériques
  vérifient le banc et n’expriment aucune précision expérimentale.
