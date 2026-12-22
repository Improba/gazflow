# D02 · Perte simultanée de deux compteurs sur trois mailles

Recette de développement définie avant l’implémentation. Elle reprend la
[topologie et la série de 16 instants](../../../testing/estimation-d02-multiloop.md)
avec deux modifications. Les pertes en pression au carré **et** tous les K
sont multipliés par 100, de sorte que les débits de vérité ne changent pas.
Un quatrième manomètre en D sert de contrôle. A reste la référence. La
pression de E, l’injection de A et les sept débits sont toujours masqués.
Les injections en B et C sont les deux cibles supplémentaires.

1. Série exacte. Retirer les mesures des deux compteurs B et C sur les
   16 instants. Rejouer aussi en retournant les orientations et l’ordre de
   déclaration, puis en retirant BC. Pour chaque configuration, vérifier
   tous les états contre les pressions imposées et les débits obtenus par
   inversion locale, y compris les passages par zéro et les deux sens.
   Exiger des erreurs < 10⁻⁵ Pa et < 10⁻⁸ kg/s, des résidus nodaux
   < 10⁻¹⁰ kg/s et de conduite < 0,1 Pa².
2. Série perturbée. À chaque indice i, pour chaque nœud j de 0 à 4,
   ajouter aux pressions disponibles le bruit
   `(7i + 11j) modulo 25 − 12` Pa et aux injections disponibles
   `0,001 × ((i + 3j) modulo 5 − 2)` kg/s. Les écarts-types déclarés
   valent 30 Pa et 0,005 kg/s. Les deux compteurs B et C ne sont disponibles
   qu’aux indices 0, 4, 9 et 14. Aux autres instants B est absent et C de
   qualité mauvaise. Retarder de 1 s le manomètre C à l’indice 5, déclarer
   A suspect à 6 et B agrégé à 7. À l’indice 8, biaiser D de +900 Pa.
   Exiger le refus aux quatre indices 5 à 8 et uniquement à ceux-ci.
   Comparer les injections récupérées au maintien des dernières mesures
   disponibles et la pression E au maintien du dernier instantané ordinaire
   disponible, aux mêmes instants. Exiger une erreur absolue moyenne
   inférieure au maintien pour chacune des deux grandeurs, des erreurs
   maximales < 0,5 kg/s et < 250 Pa, une couverture descriptive ≥ 90 %
   sur chaque grandeur. Afficher aussi les demi-largeurs et le coût par appel.
3. Contre-épreuves. Vérifier la détection d’un ancrage absent, les
   perturbations d’incertitude et le retour strict au calcul ordinaire
   en l’absence de panne.

Ce banc est synthétique. Le calcul de vérité n’utilise aucun solveur du
module d’estimation. Il suppose la même loi de perte et les mêmes K.
Les archives publiques réservées ne sont pas utilisées.
