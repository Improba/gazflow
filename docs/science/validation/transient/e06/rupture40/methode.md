# R21 · Modèle autonome de rupture à deux sorties

## Objet et échelles

Une coupure franche instantanée crée deux sorties de pleine section.
Les deux jets sont supposés libres, sans interaction, sans stockage dans
la coupure. Aucune matière ne traverse la coupure d'une conduite à l'autre.
Le gaz parfait au repos et les dimensions de référence sont ceux du
[témoin E06](../detente/README.md), p₀ = 5,13 MPa absolus, T₀ = 283,15 K,
γ = 1,4, R = 8,31446261815324/0,0280134 J/(kg K), L = 61,654 m et
A = π (0,0408 m)²/4. La contre-pression vaut 0,1 MPa.
Aucun frottement ni transfert de chaleur. La géométrie ramifiée est
synthétique. Les deux côtés contiennent initialement 4,92044 kg chacun.

```text
fond G            lèvre G   lèvre D            séparateur        fond B
  |======= L, A ======|       |===== L/2, A ======+=== L/4, A/2 ===|
                                                 +======= 3L/4, A/2 ========|
                                                                       fond C
  <--------- xG                                  xD --------->
```

On résout les [équations conservatives d'Euler](../detente/paroi/README.md)
en unités L, c₀ = √(γRT₀), p₀. Les temps sont exprimés en L/c₀,
les masses volumiques en p₀/c₀². L'abscisse augmente de chaque lèvre
vers les fonds. Les vitesses d'éjection sont donc négatives sur les
deux côtés. Les quantités de mouvement rendues par côté sont orientées
selon ces axes locaux, opposés en coordonnées globales.

## Schéma et raccord

On reprend le schéma de [décompression E06](../detente/paroi/euler.py)
sur maillage uniforme. Les moyennes conservatives U = (ρ, ρv, E) donnent
p = 0,4 (E − ρv²/2). On reconstruit ρ, v, p par minmod, pente nulle aux
lèvres et fonds. Le flux de Rusanov utilise le maximum des deux |v| + c,
avec F = (ρv, ρv² + p, v(E+p)). Aux fonds, l'état miroir annule les flux
de masse et d'énergie. Chaque lèvre fournit son propre flux F(U★) en
utilisant le dernier invariant local v − 5c. On a c★ = (5c − v)/6,
v★ = −c★, p★ = p(c★/c)⁷. Ce modèle impose une détente sonique, il ne
résout pas le jet. Une contre-pression non positive ou supérieure ou égale
à p★, un intérieur non subsonique, une densité ou pression non positive,
un état non fini ou un CFL supérieur à 0,45 interrompent la campagne.
Ces tests de calcul ne détectent pas une transition de phase physique.

Le raccord représente une cloison longitudinale immobile qui partage
une section en deux passages parallèles égaux. Le tronc conserve une
seule moyenne transversale. Il voit les premières primitives moyennées
des deux branches pour sa dernière pente, chaque branche voit la dernière
cellule du tronc pour sa première pente. On calcule deux flux de Rusanov,
un par demi-face du séparateur. Chaque branche reçoit son flux et le
tronc emploie la demi-somme. On ferme ainsi masse, impulsion axiale et
énergie exactement au niveau discret. Le modèle implique un mélange
numérique dans la maille commune. Il n'impose ni pression statique
commune aux trois traces ni loi empirique de perte. Ce n'est pas une loi
de té coudé, de changement de section ou de jonction industrielle.

Les deux étages de Heun sont évalués avec Δτ/Δx = 0,2. Pour chaque
tronçon d'aire relative a, l'intégrale des états vaut a Σ Uᵢ/N.
On en retranche l'intégrale initiale et a Σ Δτ (F₀ − Fₙ), flux moyennés
sur les deux étages. Le contrôle par côté recalcule ce résidu avec
uniquement la lèvre et les fonds extérieurs. Le contrôle du séparateur
compare les trois intégrales de flux. Le passage en SI multiplie les
composantes par ALp₀/c₀², ALp₀/c₀ et ALp₀.

## Contrôles indépendants et raffinements

À τ = 5/8 la solution non perturbée par les fonds est la même dans les
deux branches à distance identique de la coupure. Les cellules de
référence sont des [moyennes analytiques conservatives](../detente/amorcage/ideal.md).
On compare p(U) à la pression de cette moyenne, pondérée en volume.
La [masse exacte émise](../detente/detente.py) vaut 1,029903285 kg
sur chaque côté. À τ = 2,5 on remplace la référence par la moyenne des
deux cellules filles de la grille suivante avant de calculer la pression.
L'ordre observé vaut log₂(e_N/e₂N). Δτ et Δx changent ensemble.
La réduction des écarts entre grilles ne démontre ni unicité de la
solution limite au séparateur, ni justesse physique du raccord.

Un autre repère, exploratoire, concerne le retour du premier front réfléchi
dans le tube droit. Il suit v − c = (2ξ − 5)/3 dans l'éventail de détente
où ξ = x/τ. D'où dξ/d ln τ = −(ξ + 5)/3. À partir du fond de distance
d, le front part de ξ = 1 à τ = d, puis atteint la lèvre ξ = 0 à
τ = d (6/5)³. Cette date vaut 1,728 pour le tube droit. Sur la branche
courte d = 3/4, une première perturbation transmise sans retard à la
jonction atteindrait la lèvre à τ = 1,296. Le calcul numérique diffuse
les fronts. Ces dates ne sont pas des seuils de détection instrumentale.

## Complément exploratoire, référence après réflexion sur le tube droit

On prolonge par symétrie autour du fond. Tant que les caractéristiques
considérées viennent des deux détentes initiales et non de la zone
influencée par la lèvre, les [invariants d'Euler](../detente/amorcage/ideal.md)
permettent de calculer la solution isentropique dans la zone réfléchie.
Pour ce contrôle dérivé ici, on pose

```text
r = (5 − v − 5c)/10         s = (5 + v − 5c)/10
c = 1 − r − s               v = 5(s − r)             p = c⁷
λ₊ = 1 − 6r + 4s            λ₋ = −1 − 4r + 6s
```

On cherche la position X et le temps T comme fonctions de r et s.
À s constant, Xᵣ = λ₋ Tᵣ. À r constant, Xₛ = λ₊ Tₛ. L'égalité des
dérivées croisées donne c Tᵣₛ = 3(Tᵣ + Tₛ). À s = 0, la caractéristique
réfléchie trouvée plus haut impose T(r,0) = (1−r)⁻³. Par symétrie,
T(0,s) = (1−s)⁻³. On vérifie par substitution que

```text
z = rs/c                    T = (1 + 6z + 6z²)/c³
X = 1 + I(r,s) − I(s,s)
I(r,s) = λ₋T + 2(1 − 6s + 6s²)/c² + 8b(1 − 2s)/c³ + 6b²/c⁴
b = s(1−s)
```

La formule de X résulte de l'intégration de λ₋ Tᵣ depuis le fond
X(s,s) = 1. Les [tests du calcul](test_retour.py) vérifient les deux
bords, les deux caractéristiques et les refus. La [référence](retour.py)
inverse T puis X par dichotomie dans le triangle 0 ≤ s ≤ r ≤ 1/6.
Cette restriction exclut les invariants qui seraient régis par le
comportement ultérieur à la sortie. À τ = 2,5, r = 1/6 donne x ≈ 0,12188.
On conserve seulement 1/4 ≤ x ≤ 1. On compare ici la pression analytique
au centre à la pression de la moyenne conservative de la cellule, dans
une zone régulière. L'écart inclut cette différence d'échantillonnage.
Ce contrôle n'utilise ni loi de mélange ni approximation du séparateur.

## Complément avec frottement

La variante suit la [loi E06 à paroi adiabatique](../detente/paroi/README.md).
On applique un demi-pas local de durée dimensionnelle δt avant et après
Heun. À densité et énergie totale constantes, la vitesse en m/s passe
de u à u/(1 + α) avec α = δt f |u|/(2 Dᵢ). On ajoute séparément au bilan
l'impulsion du freinage, variation de la quantité de mouvement intégrée
dans les volumes. Le facteur de Darcy vaut 0,010. Les diamètres Dᵢ sont
0,0408 m pour les deux conduites principales et 0,0408/√2 m pour les
branches. La représentation équivalente des passages en tubes circulaires
de demi-section ignore les pertes de raccord. L'énergie cinétique dissipée
reste dans le gaz. Le [complément au protocole](complement.md) sépare
ce contrôle des résultats initiaux.
