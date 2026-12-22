# Tester la première réflexion sur une décharge d’azote

Plan fixé avant extraction des écarts sur cette fenêtre. L’essai, ses
extrema et plusieurs comparaisons antérieures sont déjà connus. Il s’agit
d’une comparaison exploratoire sur le [même essai 11](../../azote/README.md).
Les corrections thermiques et de paroi étudiées ailleurs ne sont pas
ajustées ici.

1. Reprendre les seize pressions intérieures PT201 à PT216 du classeur
   SINTEF et leurs distances à 10 °C. Vérifier les empreintes, les unités
   et la cadence. Utiliser la médiane de chaque voie de −45 à −5 ms comme
   référence locale. Comparer les **baisses** en bar.
2. Représenter le tube expérimental par la moitié droite d’un tube
   symétrique coupé en son milieu. L’autre moitié ne communique pas avec
   celle-ci. Chaque moitié mesure 61,654 m. Prendre le diamètre de 40,8 mm,
   la pression initiale de 51,3 bar absolus, 283,15 K et une contre-pression
   de 1 bar absolu. La réflexion supposée est celle d’un fond rigide.
3. Interroger la CLI par deux lots de huit positions. Comparer à chaque
   date du calcul du rang 70 au rang 120 inclus, le départ étant de rang
   zéro. Cela couvre toute la tranche entre le premier contact avec le
   fond idéal et le retour à l’ouverture, sur la grille du calcul.
4. Prendre la médiane des mesures à ±100 µs de chaque date, sans décaler
   le départ. Répéter à −1 ms et +1 ms pour décrire la sensibilité à une
   origine temporelle incertaine. Cette variation ne constitue pas un
   intervalle de confiance.
5. Pour isoler l’effet du fond dans le modèle, calculer aussi la détente
   simple qui se propagerait sans réflexion. Avant le retour à chaque
   capteur, contrôler l’égalité des deux modèles. Après le retour théorique,
   comparer les erreurs absolues moyennes sur les mêmes couples
   capteur et date. Compter séparément améliorations et dégradations.
   Publier aussi les écarts par voie et le plus grand écart signé en
   valeur absolue. Aucune exclusion selon la qualité d’accord.
6. Les observations sont corrélées. Un meilleur accord ne qualifie
   ni une ouverture réelle de réseau ni les températures ou débits calculés.
   Les instants de réflexion utilisés pour répartir les observations sont
   des prédictions de la solution idéale, sans acquisition indépendante du front.
