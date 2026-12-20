# B14 · Sensibilité des trois journées du 11 au maillage et au pas

Ce protocole est fixé avant le calcul des variantes raffinées. La
[référence de service](service11.md) à 300 s et 28 cellules par conduite
est connue. Reprendre ses trois jeux de commandes, TR-BDF2 à pas imposé,
les tolérances de résolution 10⁻¹⁰ et 10⁻¹², chaque équilibre initial
recalculé à froid et les [contrôles B14](journee.md), y compris le défaut
de masse cumulé de 10⁻⁷ kg. Les cas historiques v1 et v2 restent distincts.

Chaque conduite mesure 55 km. Les plafonds de maille de 2 000, 990 et
495 m donnent respectivement 28, 56 et 112 cellules. Vérifier ces nombres
sur les huit conduites à tous les pas. Les couples (pas en secondes,
cellules par conduite) sont (300, 28), (150, 28), (75, 28), (150, 56),
(75, 56) et (75, 112). Rejouer chaque cas dans un second processus.
Ne conserver comme journées vérifiées que celles qui satisfont le
[lecteur B14](check_active_day.py), avec les pas attendus sans réduction,
commandes inchangées et trajectoires reproduites. Rapporter aussi les
écarts numériques d’une journée complète en cas de refus physique.

Comparer chaque paire successive en temps à 28 cellules et en espace
à 75 s. Examiner aussi (150, 56) contre (75, 56) et (300, 28) contre
(75, 112). À chaque instant commun après le départ, sans interpolation,
mesurer les maxima absolus sur les 11 pressions nodales, les 11 débits
d’entrée d’arc, les deux débits de combustible et le stock. Séparer la
différence de stock initiale de celle des variations depuis le départ.
Publier les marges minimales de pression de chaque trajectoire sur tous
ses points, pour vérifier qu’un respect des bornes au pas grossier ne
masque pas une violation détectable au pas fin.

Pour l’étude du raffinement, comparer aussi les trois niveaux sur une
même grille d’observation, soit 288 fins de pas en temps et 1 152 en
espace. Indiquer si les écarts maximaux diminuent. Le raisonnement
s’inspire des [principes de vérification de la NASA](https://www.grc.nasa.gov/www/wind/valid/tutorial/spatconv.html).
Deux écarts décroissants n’établissent ni le régime asymptotique ni une
borne d’erreur. Aucun nouvel objectif de précision ni extrapolation
de Richardson. Les minima entre deux pas et la réalité des commandes
restent inconnus.
