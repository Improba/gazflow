# Encadrement avec réflexions et vanne à course finie

## Équations et causalité

On reprend le [changement de variables de la campagne 46](../regulation46/preuve.md).
Les coordonnées sont u = t − s et v = t + s, où s mesure le temps
de trajet depuis la cuve. On note y la perte de masse de la cuve
depuis le départ, d l'excès de demande par rapport à 3 kg/s, K = 200 λ √π
et C = K/2. Le profil de départ est soustrait aux deux invariants.

~~~
P₀² = 2 812,5² + 9 K (v−u)
q = 3 + (r+l)/2                  P = p/1600 = P₀ + (r−l)/2
r_u = l_v = g = C (9/P₀ − q|q|/P)

cuve    u = v = t                l = r + y/2
                                 y' = d − r − y/4
vanne   v = u + 8 = t + 4        r = V − l
~~~

V vaut deux fois l'excès de débit sur les 3 kg/s initiaux. Pour une
course de durée T, chaque ordre à la date a ajoute à V la rampe
±(4/T) min(T, max(0,t−a)), avec alternance des signes à partir de +.
Le [calcul](service.py) contrôle la fin de chaque course avant l'ordre
suivant. Il vérifie P < 3 000 à la vanne, soit p < 4,8 MPa. La loi de
débit critique du [protocole](../regulation42/criteres.md) reste donc
applicable. La grandeur V est continue, même au début d'une course.

Pour u ≤ 0 et v ≤ 4 le régime est inchangé. Le calcul part de ces
valeurs nulles de r et l, puis parcourt v croissant, et pour chaque v,
u croissant. Il s'arrête à t = 16, soit u+v = 32. La dernière valeur de
v est 20 à la vanne. Les carrés de côté h = 1/n sont coupés en triangles
aux deux bords. À v donné, la vanne ne lit que les commandes jusqu'à
v − 4, déjà calculées sur la diagonale de cuve. Le programme échoue si
un ordre reste incertain assez longtemps pour invalider ce décalage.
Plus précisément, après la colonne j, si le crochet en attente commence
au nœud i, il faut j−i < 4n. La prochaine heure de vanne
(j+1)/n − 4 ne dépasse donc pas i/n. Même en cas d'égalité, la
nouvelle rampe y contribue encore pour zéro.
Cette progression inclut les réflexions de la perturbation initiale et
du repli. Elle n'impose aucune date historique à la vanne.

Sur chaque intervalle de commande, l'intégration des deux invariants
sur leurs caractéristiques et celle de y donnent localement une solution
unique. En effet, au voisinage d'un bord on substitue la valeur incidente
dans la donnée sortante. Il n'y a pas deux réflexions sur une bande
de durée inférieure à quatre secondes. Les différences des intégrales
sont donc majorées par une constante de Lipschitz multipliée par la
durée de la bande et par la différence maximale des fonctions. Prendre
la bande assez courte donne une contraction. On poursuit tant que les
valeurs restent dans un domaine borné avec P strictement positif.
Les changements de pente de V et le saut de d donnent des fonctions
continues, lipschitziennes par morceaux, dont les dérivées utilisées
ci-dessous existent presque partout. Les seuils de l'hystérésis sont
traités dans leur ordre d'apparition.

## Pentes sur une cellule entière

Pour calculer une quadrature à erreur contrôlée malgré les ruptures de
pente, on transporte aussi les dérivées transverses R = r_v et L = l_u.
On a R_u = g_v, L_v = g_u. Sur les diagonales, la dérivation le long
du bord donne

~~~
cuve     L = R + y'/2
vanne    R = V' − L − 2g
~~~

R entre par le côté u constant, L par le côté v constant. Une entrée
manquante sur un triangle est fournie par la diagonale. Les dérivées
entrantes sont des intervalles sur tout le côté. Les pentes de V sont
élargies à l'enveloppe des deux pentes possibles pour tout pas pouvant
contenir une extrémité de rampe.

Les majorations sont vérifiées cellule par cellule. Voici le détail
du raisonnement de continuation. Partir des hypothèses strictes
|g|, |g_u|, |g_v| < 1 et |R|, |L|, |y'| < 15.

1. Élargir les pentes transverses entrantes de h. À la cuve, évaluer
   y' avec r élargi de 16h depuis le coin inférieur et y élargi de
   15h. Vérifier |y'| < 15 et borner L depuis la diagonale, avec
   un élargissement de h. À la vanne, borner R depuis V' − L avec
   un élargissement de 2+h. Vérifier |R| et |L| < 15.
2. Depuis le coin inférieur, ajouter à r l'intervalle [0,h]R puis
   [−h,h], et à l l'intervalle [0,h]L puis [−h,h]. Le chemin par deux
   segments reste dans la cellule en prenant le bon ordre, y compris
   sur les triangles. Les deux valeurs extrêmes de v−u encadrent P₀.
   Évaluer q, P et g sur ces intervalles. Vérifier P > 2 700 et |g| < 1.
   Resserrer les pentes de bord avec cet intervalle de g. À la cuve
   utiliser [0,h]g pour la contribution de r_u et [0,h]y' pour y.
3. Calculer g_u et g_v puis vérifier que leurs modules restent
   strictement inférieurs à 1. Avec a = C |q|/P et b = a q/P, les
   formules sont valides même à q = 0, puisque (q|q|)' = 2|q|.

~~~
g_r = b/2 − a               g_l = −a − b/2
g_P₀ = b − 9 C/P₀²          H = 9 C/P₀
g_u = g_r g + g_l L − g_P₀ H
g_v = g_r R + g_l g + g_P₀ H
~~~

Ces inégalités strictes excluent une première sortie des bornes
supposées en progressant par temps croissant dans la cellule.
Aux discontinuités de pente, le même argument s'applique de chaque
côté, les traces entrantes et toutes les pentes de bord possibles étant
incluses. Il porte sur les dérivées le long des trajectoires où elles
sont transportées, R à v fixé et L à u fixé. Pour les côtés sortants,
ajouter h g_v à R et h g_u à L. Depuis la diagonale, utiliser [0,h]
au lieu de h car les longueurs de trajet varient. Seuls les côtés
intérieurs au domaine servent à la suite.

## Intégration et passage entre nœuds

Si f est absolument continue avec f' dans [a,b] presque partout,
l'erreur du trapèze est l'intégrale de (h/2−x)f'(x) sur [0,h].
Sa valeur absolue est au plus (b−a) h²/8. Cette borne s'applique
à g dans chaque direction, puis à y' sur la diagonale avec
y'' = −g − R − y'/4. Le repli tombe sur un nœud. On prend le d du
segment considéré, sans intégrer à travers son saut.

Un premier encadrement de chaque incrément d'invariant est
h g(départ) + h² [a,b]/2 par intégration du reste. Il sert à évaluer
g en fin de pas, avec la condition de bord si nécessaire. Pour y,
à la prédiction comme à la correction, on résout

~~~
(1+h/8)y₁ = (1−h/8)y₀ + hd − h(r₀+r₁)/2 + erreur du trapèze.
~~~

Les valeurs corrigées servent à réévaluer la source pour la suite.
Les opérations s'effectuent sur les extrémités entières en unités
de 10⁻¹². Les quotients arrondissent vers l'extérieur. Le profil et
l'encadrement de √π sont ceux de la [campagne 46](../regulation46/contact.py).

Sur chaque segment, y₀ + [0,h]y' encadre toutes les pertes et
3 + d − y' tous les débits de raccordement. Le contrôle de stock exige
−750 < y < 12. Il faut q < 10 à l'injection et
3 + d + max(0,−q) < 10 au soutirage. Avec ces inégalités strictes, le
bilan de cuve sert toute la demande. Le débit q = 3 + r + y/4 à la
cuve est continu, même au repli. Les bornes de débit obtenues presque
partout sur chaque segment valent donc aussi à ses deux extrémités,
avec les deux valeurs unilatérales de demande contrôlées au repli. Pour un minimum, les bornes basses
sur les segments donnent une borne inférieure et les bornes hautes aux
nœuds donnent une borne supérieure.

Dès qu'un segment peut contenir le seuil actif, le signe de y' doit
prouver la traversée monotone jusqu'au premier nœud certainement de
l'autre côté. Aucun retour n'est alors possible sur ce groupe de
segments. Un groupe traversant le repli est refusé. Sur sa durée Δ,
on élargit les cordes entre extrémités basses et entre extrémités hautes
de Δ² sup|y''|/8. Leurs intersections avec le seuil encadrent l'ordre.
On change le signe de y et du seuil pour traiter une descente.

## Témoin analytique sans frottement

À K nul, le trajet aller-retour donne exactement
r(t,t) = V(t−4) − r(t−8,t−8) − y(t−8)/2, avec signaux nuls pour t < 0.
Notons G la convolution causale avec exp(−t/4). Jusqu'à 16 s inclus,

~~~
y = G[d − V(t−4) + V(t−12)] + G²[d(t−8) − V(t−12)]/2.
~~~

Sur l'échelon unité et la rampe t positive, G donne respectivement
B = 4(1−exp(−t/4)) et J = 4(t−B). G² donne C₂ = 4(B−t exp(−t/4))
et J₂ = 4(J−C₂). Toutes ces fonctions valent zéro aux temps négatifs.
Le [test](test_service.py) de B résout les trois seuils par dichotomie
décimale puis compare les 320 pertes aux nœuds de la grille à 20.
Ce témoin numérique indépendant vérifie les signes et les réflexions.
La preuve avec frottement repose sur les intervalles ci-dessus.
