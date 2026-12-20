# Premier pas, pourquoi une moyenne exacte peut donner une pression trop basse

Lors d’une décharge sonique, la première cellule contient à la fois
du gaz accéléré et du gaz encore au repos. Le solveur en conserve une
moyenne. Interpréter cette moyenne comme un état uniforme, puis effectuer
une détente isentropique jusqu’à la sortie, modifie la pression calculée
à cette face. On peut isoler cet effet sans données de capteur.

## Une référence analytique indépendante

On utilise les [invariants de Riemann pour Euler](https://www.clawpack.org/riemann_book/html/Euler.html)
et la définition des [moyennes de volume fini](https://www.clawpack.org/riemann_book/html/Approximate_solvers.html)
de Ketcheson, LeVeque et del Razo. Le gaz parfait est au repos avant
ouverture instantanée, sans source ni réflexion. Son rapport des capacités
thermiques vaut 7/5. L’abscisse augmente vers le fond fermé. L’unité de
pression est la pression initiale p₀, celle des vitesses la célérité initiale
c₀, celle des densités p₀/c₀². L’énergie par unité de volume se mesure en p₀.

Pour ξ = x/(c₀t) entre 0 et 1, la vitesse v et la célérité c vérifient
v + c = ξ et v − 5c = −5. On en déduit c = (5 + ξ)/6, v = 5(c − 1),
ρ = 1,4 c⁵ et p = c⁷. Au-delà de 1, le gaz reste au repos. À la face
sonique, p★ = (5/6)⁷. La solution concerne uniquement l’intérieur du tube.

L’[intégration directe](initial.py) calcule les moyennes des trois quantités
conservées par intégration de polynômes. Sur une fraction de cellule dans
l’éventail, si A et B désignent les célérités aux deux bords, la moyenne de
cᵏ vaut la somme des Aⁱ Bᵏ⁻ⁱ pour i de 0 à k, divisée par k + 1. Cette
formule ne nécessite pas de soustraire deux puissances voisines. Les trois
polynômes sont 1,4 c⁵, 7(c⁶ − c⁵) et 20 c⁷ − 35 c⁶ + 17,5 c⁵. Une cellule
traversée par la tête de la détente est découpée au rayon ξ = 1 et les
deux moyennes sont pondérées par leurs longueurs.

## Quelle part vient du premier étage ?

Soit λ = c₀ Δt/Δx₁, avec Δx₁ la longueur de la première cellule.
Au premier étage de Heun, la sortie fournit le flux sonique exact du gaz
initial et la face intérieure reçoit le flux du gaz au repos. Ces deux
flux sont constants pendant Δt si λ < 1. Sans terme de paroi, le prédicteur
d’Euler ainsi obtenu représente donc **exactement la moyenne conservative**
du premier volume au temps Δt, aux erreurs d’arrondi et de résolution du
bord près.

Le calcul historique reconstruit alors les variables primitives à partir
de cette moyenne. Il utilise à la sortie la pression locale
p [(5c − v)/(6c)]⁷. Pour le second étage, les pentes limitées de part et
d’autre de la première face intérieure sont nulles car la deuxième cellule
et la troisième sont encore identiques. On peut donc calculer directement
le flux de Rusanov, terminer le premier pas de Heun et réévaluer la sortie
sur l’état accepté.

| λ | Écart du bord sur le prédicteur | Écart du bord sur le premier état accepté |
|---:|---:|---:|
| 0,225 | −1,2400 % | −1,1186 % |
| 0,1125 | −0,6517 % | −0,6185 % |
| 0,05625 | −0,3333 % | −0,3246 % |

Ces écarts sont relatifs à p★. La première colonne de résultats mesure le
bord utilisé pour le second étage, la suivante le bord réévalué au début
du pas suivant. Tous deux se rapportent au même instant physique Δt.
Le minimum sur tous les étages n’est pas nécessairement celui des états
acceptés. À λ fixé, affiner l’espace réduit la durée du défaut initial
mais laisse ces deux erreurs relatives inchangées. Ces valeurs ne donnent
ni le minimum sur toute la trajectoire, ni l’erreur en azote réel.

Depuis ce répertoire, `python3 -B initial.py` reproduit le tableau avec la
bibliothèque standard. Le [contrôle croisé](test_initial.py) compare
l’intégrale à la projection numérique sur des cellules entièrement ou
partiellement dans l’éventail et vérifie les premiers étages du banc.
