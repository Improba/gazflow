# Ce que borne le calcul

## Mesure, repli et temps de trajet

On prolonge le [banc continu](../regulation47/preuve.md), indépendant du
solveur GazFlow. On garde ses variables, ses deux lois de bord et ses
calculs par intervalles. La perte de masse de la cuve est y, la marge
au minimum vaut 12 − y en kilogrammes. Avec d l'excès de demande sur
3 kg/s, r et l les deux invariants après soustraction du profil initial,
les conditions à la cuve sont

~~~
y' = d − r − y/4       l = r + y/2       q = 3 + d − y'.
~~~

La commande d'ouverture répond au passage de y à 5 en montée. Le rappel
répond au passage à 3 en descente. Le régulateur voit y(t − m), nul pour
t < m. Comme le retard est fixe et la lecture continue, les franchissements
sont ordonnés et chacun donne un ordre m secondes plus tard. Il faut
donc décaler chaque franchissement de la **nouvelle** trajectoire. Ajouter
m aux dates de la campagne 47 serait erroné dès le rappel. Le saut de d à
zéro tombe sur un nœud à 5 + b pour A ou 4 + b pour B, en secondes.

Le premier signal émis par la vanne met 4 s à parvenir à la cuve. Avec
les [encadrements à 40 subdivisions](../regulation46/resultats.json),
il n'arrive pas avant 5,497306 + m pour A et 5,300289 + m pour B.
Si la pointe est maintenue, y atteint 12 au plus tard à 5,411279 et
4,309231 s respectivement. Le trajet retour depuis la cuve via la vanne
demande 8 s. Ainsi, jusqu'au premier contact de la pointe maintenue,
aucune modification de la commande due à m ≥ 0 ne peut agir sur la cuve.
Un repli strictement postérieur à la borne haute du contact arrive trop
tard pour tout m ≥ 0. Le [calcul](retard.py) vérifie que les intervalles
des contacts précoces recoupent ceux de la campagne 46 et publie pour eux
l'encadrement plus précis de cette campagne. La réciproque serait fausse
pour un service prolongé.

## Commande interrompue

Le débit en tête vaut 3 + V/2, où V varie entre 0 et 4. Quand toutes
les courses sont disjointes, on applique les rampes complètes de la
campagne 47. Sinon, le seul chevauchement admis ici est un rappel
interrompant la deuxième ouverture. Avec les dates des deux derniers
ordres a et c et la durée de course T, la position au rappel correspond
à une durée de montée L = min(T, c − a). Pour t ≥ c,

~~~
V(t) = (4/T) max(0, L − (t − c)).
~~~

Avant c on conserve la montée avec plafonnement à 4. On utilise les
bornes extérieures de L et t − c. Sur un segment qui peut contenir c,
on réunit les valeurs des deux branches et les pentes possibles. À
partir de c + L, la pente est nulle. L'intervalle de pente inclut aussi
zéro si la fin de course peut se trouver dans le segment. Ici T vaut 2
ou 4, le facteur 4/T est entier. Une ambiguïté dans l'ordre des seuils,
une autre interruption ou un régime non critique arrête le calcul.

## Contrôle en continu

La fonction `advance` reprend le calcul par cellule de la
[campagne 47](../regulation47/service.py), avec les mêmes bornes de
pentes et d'erreurs du trapèze, le terme de Darcy signé et les quotients
arrondis vers l'extérieur en unités de 10⁻¹². La grille en u = t − s et
v = t + s, où s mesure le trajet depuis la cuve, a un pas h = 1/n. On va
jusqu'à v = H + 4 à la vanne et u = v = H à la cuve. Les cellules qui
alimentent ces deux bords jusqu'à l'horizon H sont ainsi couvertes. Un
franchissement encore incertain doit dater de moins de 4 s, le calcul
de la vanne peut donc utiliser les franchissements déjà isolés. Le délai
m ≥ 0 accroît encore cette marge de causalité.

Sur un segment de cuve, on intersecte les deux estimations issues des
extrémités, y₀ + [0,h] y' et y₁ − [0,h] y', avec l'enveloppe des deux
extrémités élargie de h² sup|y''|/8. Cette dernière borne provient de
l'erreur d'interpolation affine. Elle vaut aussi quand y'' est bornée
presque partout avec y' absolument continue sur le segment. Le saut de
demande est à une extrémité et on prend la dérivée intérieure. La plus
petite marge inférieure sur ces segments et la plus petite marge supérieure
aux nœuds encadrent le minimum continu. Le contrôle exige en continu

~~~
−750 < y < 12       q < 10       3 + d + max(0, −q) < 10.
~~~

En cas de contact possible avec la limite basse de stock, on poursuit
mathématiquement le soutirage demandé jusqu'à une perte strictement
supérieure à 12 kg ou la fin de l'essai. Ce prolongement ne donne aucun
crédit de livraison. Soit a le début du premier segment suspect et z le
premier nœud certainement au-delà. On vérifie que y(a) < 12 et que
0 < p ≤ y' ≤ P sur [a,z]. Avec [l,u] encadrant y(a), le premier contact
est dans

~~~
[a + (12 − u)/P, min(z, a + (12 − l)/p)].
~~~

En effet, les intégrales des deux pentes limites bornent la croissance
depuis a. La borne stricte sur p exclut un simple effleurement. Sans
dépassement certain, on ne pourrait conclure à l'impossibilité. Comme
pour la réussite, on termine le balayage jusqu'à la vanne pour vérifier
les hypothèses de bord.

## Contrôle distinct sans frottement

Pour B avec m = b = 50 ms, le [test](test_retard.py) retire le frottement.
Les indices désignent un décalage temporel en secondes, les fonctions
sont nulles avant 0 et G est la convolution causale avec exp(−t/4).
Au raccordement, r = V₄ − r₈ − y₈/2 et y = G(d − r). En substituant
jusqu'à 24 s inclus, on obtient

~~~
y = G(d − V₄ + V₁₂ − V₂₀)
  + G²(d₈ − d₁₆ − V₁₂ + 2 V₂₀)/2
  + G³(d₁₆ − V₂₀)/4.
~~~

Pour x = max(t,0)/4, l'image de l'échelon par Gᵏ vaut
Bₖ = 4ᵏ (1 − exp(−x) Σⱼ₌₀ᵏ⁻¹ xʲ/j!). L'image de la rampe est
Jₖ = 4(Jₖ₋₁ − Bₖ) avec J₀ = 4x. Le test isole les quatre passages par
dichotomie décimale, applique le retard et vérifie que les courses de
ce témoin sont disjointes. Il confronte les ordres et les 480 pertes
de masse obtenues sans discrétiser la conduite aux encadrements à 20
subdivisions. Cette comparaison numérique vérifie les signes, les retards
et les réflexions. L'encadrement avec frottement repose sur les calculs
par intervalles.
