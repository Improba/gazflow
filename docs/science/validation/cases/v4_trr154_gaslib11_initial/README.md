# GasLib-11 TRR154 à l'état initial

Le rejeu applique les fermetures hydrauliques ISO4 documentées pour
`t = 0`. La célérité de 340 m/s fixe `ρ = p/115600`, ce que représente
le gaz idéal isotherme avec `Rₛ=400 J/(kg·K)` et `T=289 K`. Ce couple
sert à porter le produit `Rₛ T` en unités SI. Le facteur de Darcy est
`[2 log₁₀(D/k) + 1,138]⁻²`. Les conduites sont horizontales.
[Gabriel et Krug, §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf#page=7)

Le rejeu est conditionné par l'ensemble actif initial du calcul publié.
La vanne V01 est fermée et les deux premiers points de retrait atteignent
leurs minima de 40 bar issus de la topologie. Les trois pressions de
frontière viennent de l'état publié et les soutirages viennent du
fichier BCD. Avec ces conditions et trois branches d'alimentation, une
équation de continuité et l'égalité des deux pressions calculées en N04
déterminent le partage de débit. La récurrence ISO4 évalue le frottement
en aval de chaque intervalle de 5 km. Les deux pressions de refoulement incluses parmi les
six pressions intérieures ou de sortie, ainsi que huit débits sont déterminés
par la récurrence et le bilan massique. Sur les six valeurs reconstruites
de pression et les huit débits, les écarts à la publication restent
sous `3e−9 Pa` et `6e−14 kg/s`. [Provenance et reconstruction](../../transient/trr154_gaslib11/README.md)

Le cas GazFlow coupe les deux stations. Il impose aux refoulements
les pressions calculées par la reconstruction ISO4. La coupure en N04
reprend le soutirage des deux sorties situées après CS02. Le solveur
compare les six pressions libres restantes et les huit débits des
conduites. L'oracle de la matrice résout indépendamment cette coupe
par intégration analytique en pression au carré. Le seuil de 0,1 Pa
répond à la tolérance normalisée de Newton appliquée à une pression
de 5,7 MPa. Le seuil de 1e−6 kg/s couvre la même échelle numérique
sur des débits de quelques dizaines de kg/s.

La comparaison aux [sorties FAU en ISO4](observed-iso4.json) est
descriptive. Les écarts maximaux sont de 15,471 kPa à `exit01` et
0,08929 kg/s sur les conduites du partage en N04. L'intégrale
analytique indépendante donne les mêmes écarts à la récurrence aval
de 5 km. Les enveloppes initialement examinées, 20 kPa et 0,12 kg/s,
avaient été choisies après observation de l'ordre de grandeur. La
matrice qualifie le solveur face à l'intégrale analytique.

Le fichier `.bcd` définit 24 h de consignes. La qualification de la
trajectoire et celle des commandes de station demandent une référence
qui contient leurs sorties temporelles. [Données FAU](https://www.trr154.fau.de/transient-data/)
