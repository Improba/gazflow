# Premier contact avant le retour de la vanne

L’encadrement concerne les équations isothermes sans convection du
[protocole historique](../regulation42/criteres.md), avec les données
décimales exactes et une lecture continue des seuils. On ne suppose pas
que les erreurs observées décroissent à un ordre donné.

## Domaine de dépendance

Posons s = (1 600 − x)/400, en secondes depuis la cuve, Z = 1 600,
P = p/Z, K = 200 λ √π et P₀ = √(2 812,5² + 18 K s).
Le débit initial vaut 3 kg/s. En soustrayant ce régime permanent aux
deux invariants de la conduite, on obtient

* r = q − 3 + P − P₀, dirigé vers la cuve,
* l = q − 3 − P + P₀, dirigé vers la vanne,
* y = 11 250 − M, perte de stock en kg.

On prolonge fictivement la pointe sans butée et l’amont au débit
initial. Avec u = t − s et v = t + s, la perturbation se trouve dans
le triangle 0 ≤ u ≤ v ≤ 6. À u = 0, l’onde issue de la cuve commence
avec une amplitude nulle. L’invariant incident r(0,v) est nul, car
l’extérieur du cône est encore au régime permanent. Dans le triangle,

~~~
∂u r = ∂v l = g = (K/2) (9/P₀ − q²/P)
q = 3 + (r+l)/2                 P = P₀ + (r−l)/2
P₀² = 2 812,5² + 9 K (v−u)
l(t,t) = r(t,t) + y(t)/2       y(0) = 0
y'(t) = d − r(t,t) − y(t)/4    d = pointe − 3
~~~

Dans le [banc Rust](../../../../../back/crates/gazflow-core/tests/regulation42.rs),
le terme de Darcy d’un invariant est −λ c² q |q|/(2 D A p) par seconde.
Comme p = Z P, son coefficient vaut K = λ c²/(2 D A Z) = 200 λ √π,
soit 4 √π pour A et 6 √π pour B. Le profil de départ vérifie bien
d(P₀²)/ds = λ c × 9/D = 18 K. Le changement de coordonnées
donne d/dt = 2 ∂u sur le trajet vers la cuve et d/dt = 2 ∂v sur
l’autre trajet. On divise donc le terme de Darcy par deux pour
calculer g. La positivité de q est vérifiée ci-dessous.
La condition diagonale vient de P = M/4 au raccordement.
Intégrer r depuis u = 0, l depuis v = u et y depuis zéro donne un
système intégral de Volterra. Les termes sont lisses pour P et q
positifs. On peut d’abord substituer l’intégrale de r dans les données
diagonales. Sur une bande de temps assez courte, chaque différence
entre deux itérés est alors bornée par la durée de la bande multipliée
par une constante de Lipschitz et la norme uniforme de la différence
précédente. Les bornes ci-dessous permettent de prolonger la solution.
Les dérivées sont prises du côté perturbé du front.

La conduite mesure quatre secondes de trajet. Le front issu du
soutirage initial ne peut faire l’aller-retour avant 8 s. Avant le
premier ordre la vanne reste critique au débit de 3 kg/s, car la pression
en tête reste celle du régime initial (moins de 4,8 MPa) jusqu’à 4 s en
l’absence de commande. L’ordre intervient avant 4 s. Il ne peut modifier
la cuve avant sa date plus 4 s. On vérifie **après** encadrement que le
contact est antérieur à ces deux influences. On utilise uniquement cette
partie de la solution prolongée pour la décision.

## Bornes uniformes des dérivées

Par continuité, considérons les limites −1 ≤ r ≤ 0,11,
−2 ≤ l ≤ 9 et 0 ≤ y ≤ 17. Alors 1,5 ≤ q ≤ 7,56 et P ≥ 2 800,
car |P − P₀| ≤ 5 et 2 812,5 ≤ P₀ ≤ 2 820. Avec K ≤ 10,8,

~~~
−0,1 < −5,4 × (7,56² / 2 800 − 9 / 2 820) ≤ g
g ≤ 5,4 × 9 / 2 800 < 0,018.
~~~

En intégrant sur au plus six secondes de coordonnée, on en tire
−0,6 ≤ r ≤ 0,108. Pour 4 ≤ d ≤ 4,5, y reste positif après le
départ, car y' > 0 à y = 0. De plus,

~~~
y ≤ 4 × 5,1 × (1 − exp(−6/4)) < 16,32.
~~~

En intégrant l depuis la diagonale, on obtient
−1,2 ≤ l ≤ 0,108 + 17/2 + 0,108 < 9. Ces inégalités ferment
l’argument de continuité. Avant le contact, le débit à la cuve vaut
3 + r + y/4, strictement entre 0 et 10 kg/s, et les pointes restent
sous 10 kg/s. Pour y ≤ 12, y' ≥ 0,89 kg/s. Les niveaux 5 et 12 ont
donc chacun un premier passage univoque, sans possibilité de retour
sous ce niveau pendant la pointe prolongée.

Voici les majorants employés pour le reste de quadrature. Pour chaque
coordonnée u ou v, les deux premières dérivées de P₀ sont bornées en
valeur absolue par 0,02 puis 10⁻⁶. En traitant g comme fonction de
(r,l,P₀), chaque dérivée première est bornée par 0,016 et chaque
dérivée seconde par 0,002. En effet, pour q²/P les dérivées de q
valent au plus 1/2, celles de P au plus 1, et ces deux formes sont
affines. Les bornes suivantes incluent le terme 9/P₀ et utilisent q ≤ 8.

~~~
5,4 × (8/2800 + (64 + 9)/2800²) < 0,016
5,4 × (0,5/2800 + 16/2800² + 2(64 + 9)/2800³) < 0,002
~~~

Pour z = u ou v, notons Lz la somme des valeurs absolues des dérivées
premières de (r,l,P₀) selon z, et Hz la même somme pour les secondes.
Alors |g_z| ≤ 0,016 Lz et |g_zz| ≤ 0,002 Lz² + 0,016 Hz.
Les majorants suivants se vérifient par continuité, en remplaçant chaque
borne proposée dans son intégrale de longueur au plus 6.

1. r_u et l_v valent g. Pour |r_v| ≤ 0,02, l’intégrale de g_v depuis
   u = 0 vaut en valeur absolue au plus
   6 × 0,016 × (0,02 + 0,1 + 0,02) < 0,02.
   Donc |g_v| ≤ 0,0025.
2. Sur la diagonale l_u = r_v + y'/2, avec |y'| ≤ 5,1.
   La borne |l_u| ≤ 3 se ferme par
   0,02 + 5,1/2 + 6 × 0,016 × (3 + 0,1 + 0,02) < 3.
   Donc |g_u| ≤ 0,05. On a
   |y''| ≤ 0,1 + 0,02 + 5,1/4 < 1,4.
3. Pour |r_vv| ≤ 0,002, on a Lv ≤ 0,14 et Hv ≤ 0,004501
   car l_vv = g_v. Alors |g_vv| ≤ 0,0002, et son intégrale
   est au plus 0,0012 < 0,002.
4. Sur la diagonale l_uu = g_v + r_vv + y''/2 − g_u.
   Sa valeur absolue est au plus 0,7545. Pour |l_uu| ≤ 1,
   Lu ≤ 3,12 et Hu ≤ 1,050001 car r_uu = g_u.
   Donc |g_uu| ≤ 0,04 et 0,7545 + 6 × 0,04 < 1.
5. Enfin y''' = −g_u − 2 g_v − r_vv − y''/4 sur la diagonale,
   donc |y'''| ≤ 0,5.

## Arithmétique et traversée du seuil

Le [calcul](contact.py) travaille en unités de 10⁻¹², avec entiers de
taille arbitraire. Chaque division arrondit séparément vers le bas et
vers le haut. La racine carrée entière donne le plancher du profil et
le plancher augmenté d’une unité donne une borne haute. Les
[tests](test_contact.py) vérifient l’encadrement de √π par la formule
de Machin et les restes alternés de deux arctangentes.

À chaque sommet, un prédicteur d’Euler élargi de h² sup|g_z|/2
encadre la valeur terminale pour chacune des deux directions. On y
évalue g par intervalles. Le trapèze est ensuite élargi de
h³ sup|g_zz|/12. Sur la diagonale, pour chaque encadrement de r
(prédiction puis correction), on résout

~~~
(1 + h/8) y₁ = (1 − h/8) y₀ + h d − h(r₀+r₁)/2 + erreur
|erreur| ≤ 0,5 h³/12.
~~~

On en déduit l au même sommet. La source est réévaluée sur les valeurs
corrigées avant tout pas suivant. Ces encadrements propagent les erreurs
des sommets précédents, sans extrapolation de grille.

Entre le dernier sommet strictement sous le niveau et le premier
certainement au-dessus ou au niveau, les cordes entre bornes inférieures
et supérieures sont élargies de 1,4 Δt²/8. Leurs intersections avec le
niveau, limitées au segment, donnent les dates extrêmes. On arrondit
vers l’extérieur à la microseconde seulement pour le rapport.

## Effet local du repli

Au repli prévu la perte dépasse 11 kg. Après réduction immédiate, d = 0
et y' = −r − y/4. Jusqu’à la première influence possible de la vanne,
il reste moins de deux secondes à étudier. Les mêmes bornes sur les
amplitudes se ferment par comparaison avec
(11 + 0,44) exp(−2/4) − 0,44 > 2,4 comme borne inférieure de y,
et y' < 0 tant que y > 2,4. Le stock remonte donc sur cet intervalle.
La rupture de pente au repli n’intervient dans aucune quadrature de la
pointe maintenue. Après arrivée de l’onde, cet argument ne suffit plus.
