# Fermeture retardée après franchissement au nœud

Ce complément est défini avant le premier essai de vanne, après le
premier essai du Y sans vanne. Reprendre le [réseau](protocole.md)
avec une vanne idéale ouverte juste après la source. À la première
montée au-dessus de 3 000 531,25 Pa à la bifurcation, commander la
fermeture avec 1,5 s de délai. Le seuil est à mi-chemin entre deux
dates de la grille de 125 ms. Il donne une référence indépendante
de l'instant de déclenchement. La pression exacte en montée vaut
3 000 000 + 500 (t − 6) Pa. Le franchissement est donc à 7,0625 s
et la fermeture idéale à 8,5625 s.

Sur le maillage de 12,5 m, utiliser TR-BDF2 avec ses reprises Euler
et Newton standard. Pour un plafond de 250 puis 125 ms, la tolérance
de datation vaut le plafond, le pas minimum vaut sa moitié. Plafonner
les pas à ce minimum pendant la première seconde et pendant la seconde
qui suit la fermeture effective avec `PostJump`. Faire aussi un essai à
125 ms en exigeant une datation à 10 ms, sous le pas minimum. Attendre
un intervalle non résolu explicite dans cet essai seulement.

Vérifier sur chaque trajectoire les bornes des pas et leur rapport
maximal de deux, le retour aux grands pas après chaque fenêtre,
les dates imposées 2, 4, 6, 8 et 21 s ainsi que celle de l'action.
Exiger un seul déclenchement, un délai exact, le débit négatif avant
la fermeture puis nul à 10⁻⁸ kg/s près, le bilan par pas et cumulé
à 10⁻⁷ kg, et l'inversion à la bifurcation entre 9 et 12 s. Distinguer
la tolérance numérique déclarée de l'écart de datation à la référence.

Pour une fermeture réalisée à f entre 8 et 10 s, l'inventaire exact
après fermeture vaut M₀ + Q (11 − f), Q = 1 000 π/(4 c) kg/s.
La référence est l'intégrale du débit avant l'arrivée de toute onde
de retour à la source. Viser 0,001 kg par rapport à la date effective
et indiquer séparément l'écart à la commande idéale. Conserver les
écarts hors critère sans modifier les seuils.
