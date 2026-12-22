# Transposer la paroi d’acier à la fenêtre de réflexion

Plan exploratoire fixé avant calcul de ces variantes. L’essai, ses
premiers passages et la comparaison de la détente idéale sont déjà
connus. Garder les [mesures scellées](../mesures/mesures.json), leur
[protocole](../mesures/protocole.md) et les hypothèses de
[thermique40](../../detente/thermique40/README.md), sans ajustement.

1. Simuler uniquement la moitié correspondant à l’essai, avec le fond
   miroir du solveur Euler existant. Prolonger la durée à 310,598 ms
   (valeur exacte du [témoin idéal](../README.md)). Conserver les
   contrôles de régime sonique, de validité de table et de pas de temps.
   Comparer trois variantes HEOS. La première est adiabatique sans
   frottement, la deuxième ajoute la loi de Haaland à rugosité équivalente
   supposée de 0,25 µm et la troisième ajoute la convection et la conduction
   radiale dans 3,75 mm d’acier. Les trois ont le même état initial.
2. Calculer chacune sur 512, 1 024, 2 048 cellules axiales, à 32 couches
   pour l’acier. À 2 048 cellules, comparer aussi 8, 16 et 32 couches.
   Rapporter les écarts moyens et maximaux de pression entre grilles aux
   mêmes couples capteur et date. Exiger CFL ≤ 0,45, résidus de masse,
   impulsion et énergie du gaz inférieurs en valeur absolue à 10⁻¹⁰
   des flux nets correspondants et résidu énergétique gaz + acier
   inférieur à 10⁻⁹ de la chaleur transférée lorsque le métal est présent.
3. Interpoler les pressions aux 16 capteurs et aux 51 dates de rang 70
   à 120 inclus. Comparer les baisses en bar au regard de chaque
   référence locale, pour les 816 couples et leur sous-ensemble après
   le retour théorique idéal. Utiliser les mêmes dates de classement
   dans tous les cas, indépendamment de la loi de gaz ou du frottement.
4. Rapporter l’erreur absolue moyenne, le biais et l’écart signé de plus
   grande amplitude, les comparaisons par capteur et la sensibilité à
   une translation de ±1 ms des observations. Comparer aussi les erreurs
   absolues couple par couple entre les variantes les plus fines.
   Aucune exclusion selon le résultat et aucune inférence statistique
   sur les points corrélés.
