# Lot 66. Protocole fixé avant le calcul

**Nature de la preuve**. Solution analytique et étude de convergence sur
une bifurcation synthétique. Le calendrier, le réseau et les seuils sont
choisis indépendamment des nominations du 4197 et des choix du pilote.
La référence est celle des équations linéaires, sans ajustement sur une
trajectoire du moteur.

## Problème

Les trois conduites horizontales sont au repos à 3 MPa. Gaz parfait,
R = 500 J/(kg K), T = 320 K, stockage isotherme, sans frottement ni
convection. La célérité c vaut 400 m/s. Le tronc mesure 1 600 m, diamètre
1 m. Les deux branches de 3 200 m ont pour diamètres 0,6 et 0,8 m et se
terminent à débit nul. Par linéarité par morceaux, la pression imposée
à la source s'écarte de la pression initiale de 1 000 u(t) Pa.

| t (s) | 0 | 2 | 4 | 6 | 8 | 21 |
|---|---:|---:|---:|---:|---:|---:|
| u | 0 | 0 | 1 | 1 | -1 | -1 |

Chaque onde aller de pression p' transporte un débit massique A p'/c.
La somme des aires aval est l'aire A du tronc, donc la pression est
continue et les débits s'additionnent sans réflexion à la bifurcation.
Les parois réfléchissent la pression à l'identique. La première onde de
retour y prend naissance à 14 s et n'atteint la bifurcation qu'à 22 s.
Sur les 21 s simulées, avec u nul avant le départ, on obtient

* à la bifurcation, p' = 1 000 u(t − 4), q = 1 000 A u(t − 4)/c,
  partagé à 36 % et 64 % dans les deux branches,
* aux extrémités, p' = 2 000 u(t − 12),
* sur le réseau, M = 4 800 A p₀/c² + (1 000 A/c) ∫₀ᵗ u(s) ds.

## Grilles et décisions

TR-BDF2 à pas imposé. Croiser 50, 25 et 12,5 m avec 250, 125 et 62,5 ms.
Les trois couples sous le plancher Δx/(2 c (1 − 1/√2)) doivent
être refusés dès [0, 2] s. Pour les six autres, vérifier tous les pas
et comparer aussi aux 84 dates communes espacées de 250 ms. Sur chaque
trajectoire, bilan par pas et cumulé signé à 10⁻⁷ kg, continuité au
nœud à 10⁻⁸ kg/s. Aucun remplacement de pas ni changement d'intégrateur.

Les critères de précision suivants portent sur la grille la plus fine.

* À chaque pas, écart maximal à la solution exacte au plus égal à 5 %
  de l'amplitude propre de chaque pression libre et de chaque débit à
  la bifurcation. Écart de stock au plus égal à 0,001 kg.
* Aux mêmes sondes, dépassement de l'enveloppe physique ±1 limité à 5 %
  de l'amplitude. Sur la montée et sur l'inversion, observer les niveaux
  10, 50 et 90 % de chaque variation. Exiger un franchissement dans le
  sens attendu par niveau et par front, et conserver les bornes du pas
  qui le contient. Interpolation linéaire descriptive. Viser un biais
  à mi-hauteur ≤ 62,5 ms et une erreur de largeur 10 à 90 % ≤ 125 ms
  autour de la largeur exacte 1,6 s. À l'inversion, le niveau 50 %
  correspond au passage par zéro du débit.
* Mesurer séparément la variation d'erreur à pas et à maille constants.
  Pour chacun des six signaux de pression et de débit, viser la baisse
  stricte du maximum aux dates communes à chaque division par deux sur
  la diagonale. Aucune hypothèse de monotonie sur les axes séparés.

Indiquer les critères manqués, sans nouvelle sélection ni relèvement des
seuils. Les franchissements sont des diagnostics de sondes sans action
sur le calcul. Un intervalle ne renseigne ni sur les extrema entre ses
bornes ni sur des passages multiples non échantillonnés.

## Essai de fenêtres

Sur le maillage de 12,5 m, plafonner à 62,5 ms pendant 2 s à partir
de zéro et de chaque rupture de pente (2, 4, 6, 8 s). Conserver le
plafond de 250 ms ailleurs. Contrôler le calendrier et le bilan.
Comparer aux deux pas uniformes, en particulier après la dernière
fenêtre. Rapporter séparément les mêmes critères physiques pour cette
variante et le nombre d'étapes. Une fenêtre à la source ne garantit
pas le suivi du front en aval.
