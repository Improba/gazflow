# R23 · Protocole de la contre-épreuve

Les valeurs expérimentales sont connues au choix des cas. Figer les
sélections et les perturbations avant le calcul des écarts. Conserver
les deux bandes de conflit et employer les fonctions existantes de
[rosée](../rosee/rosee.py) et de [diagnostic](../../../../../scripts/hydrates-e08/equilibrium.py).

1. Prendre toutes les mesures binaires sur liquide dans la fenêtre
   commune en pression et en température du tableau 5 de [Chapoy et
   al.](https://doi.org/10.1021/je049615s) et des tableaux 5.2 et 5.3
   de [Haghighi](https://www.ros.hw.ac.uk/server/api/core/bitstreams/03880303-4c12-444c-9ca0-a25e82e8a24b/content#page=157).
   Les deux lignes retenues donnent respectivement 313 et 237,8 ppm
   molaires à 4,374 et 6,89 MPa. Prendre les pressions comme absolues.
   Utiliser la température d’équilibre liquide-vapeur comme référence de
   rosée et calculer la différence signée HEOS moins référence. Vérifier
   aussi quelle teneur HEOS placerait à cette température, à pression
   nominale. Aucun ajustement.
2. Examiner les trois pressions et trois teneurs formées du nominal et
   des deux extrêmes à ±10 % de teneur en eau et ±1,5 kPa chez Chapoy,
   ±30 kPa chez Haghighi. Prendre ±0,07 et ±0,10 K respectivement
   autour de la température d’équilibre. Considérer ces demi-largeurs
   comme des sensibilités. Rapporter tout échec de calcul sans éliminer
   le point. Une plage incomplète interdit une conclusion sur l’ensemble.
3. Couvrir les températures locales possibles dans E08 à ±0,10 K.
   Comparer le diagnostic alimenté par l’équilibre expérimental à celui
   obtenu en substituant la rosée calculée avec la même demi-largeur.
   Refaire cette substitution en ajoutant à cette demi-largeur le plus
   grand déplacement observé sur les neuf calculs par rapport au nominal.
   Découper l’axe des températures aux contacts des intervalles et mesurer
   les largeurs de désaccord en kelvins. Séparer réponses opposées sur
   l’eau et perte de décision sur la possibilité d’hydrates.
4. Employer les sept lignes du tableau 6 et la composition du tableau 3
   de [Burgass et al.](https://doi.org/10.1016/j.fluid.2020.112873).
   Contrôler le refus du mélange. Simuler l’erreur de saisie « méthane
   pur » à état identique. Pour isoler la composition, imposer des deux
   côtés une rosée fictive de 283,70 ± 0,10 K. Comparer séparément les
   températures publiées à l’encadrement méthane pur là où il existe.
   Garder les phases observées et les teneurs publiées sans interpréter
   les points de givre comme des mesures de rosée sur eau liquide.
