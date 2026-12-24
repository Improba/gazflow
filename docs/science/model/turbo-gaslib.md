# Cartes de turbocompresseur GasLib

La carte prend le débit volumique réel à l’aspiration Q₁ en m³/s et la
vitesse n en tr/s. Les polynômes GasLib utilisent Q₁ en m³/s et 60n en
tr/min. Pour la hauteur et le rendement, les neuf coefficients sont lus
par degré croissant en vitesse, à l’intérieur de chaque degré croissant
en débit. La hauteur de la carte est convertie de kJ/kg en J/kg.
[Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12)

La vitesse est une inconnue des équations de machine. Le résidu
`TurboMap::head_residual` renvoie H_carte(Q₁,n) − H_requise en J/kg.
La loi thermodynamique calcule H_requise aux pressions d’aspiration
et de refoulement. Le rendement de carte sert à la puissance et à la
température de refoulement. Le résidu transmet les dérivées par rapport
au débit d’aspiration, à la vitesse et à la hauteur requise.
[Fermeture thermodynamique](04-stations.md) · [Code de la carte](../../../back/crates/gazflow-core/src/elements/station/turbo.rs)

| Source de la limite | Marge de pompage | Marge d’étouffement |
|---|---|---|
| Courbe quadratique de hauteur en fonction de Q₁ | H_pompage(Q₁) − H_carte(Q₁,n), en J/kg | H_carte(Q₁,n) − H_étouffement(Q₁), en J/kg |
| Ligne mesurée de débit en fonction de n | Q₁ − Q_pompage(n), en m³/s | Q_étouffement(n) − Q₁, en m³/s |

Chaque marge vaut zéro sur sa limite et est positive du côté admissible.
Les marges de vitesse valent n − n_min et n_max − n, en tr/s.
Les courbes ajustées du fichier sont évaluées en continu à partir des
coefficients publiés. Si un ajustement de bord est absent, les mesures
déclarées de la ligne de pompage ou de l’isoligne
`efficiencyOfChokeline` sont interpolées linéairement entre deux vitesses.
Le modèle refuse une demande hors de la plage échantillonnée et des données
de courbe absentes ou ambiguës. Les cartes de hauteur et de rendement
requièrent les ajustements biquadratiques. La commande de station décide
de l’action à prendre lorsqu’une marge est franchie.
[Format des courbes et des isolignes](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=13)

## Point de contrôle GasLib-11

À 5 200 tr/min et Q₁ = 4 m³/s, le calcul indépendant des polynômes
de `T_CS2_M4` donne H_carte = 39 220,17056 J/kg, η = 0,84043116736,
une marge de pompage de 21 098,03184 J/kg et une marge d’étouffement
de 20 971,37296 J/kg. À cette vitesse, les intersections des courbes
avec l’isoligne de vitesse bornent le débit à 3,27625550 et
5,59566609 m³/s sur la branche physique. Le point satisfait les
deux marges de vitesse. [Données GasLib-11](https://gaslib.zib.de/testData.html)

Pour du méthane pur aspiré à 25 bar absolus et 300 K, la fermeture à
l’aspiration donne 3 226 574,514 Pa de pression de refoulement,
3 131 081,834 W à l’arbre et 322,0693 K en sortie par le bilan
d’enthalpie (322,6620 K avec l’ancienne forme fermée, voir
[04-stations](04-stations.md)). Le test vérifie
aussi la dérivée du résidu vis-à-vis de n, les quatre diagnostics de
limite et l’interpolation entre deux vitesses mesurées. Hors enveloppe,
l’évaluation conserve les marges signées, puis la vérification du point
nomme la limite franchie.
[Calcul thermodynamique indépendant](04-stations.md#point-de-contrôle-gaslib-11) ·
[Tests de la carte et de l’enveloppe](../../../back/crates/gazflow-core/tests/machine_turbo.rs)
