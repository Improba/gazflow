# R21 · Décharge d’une cuve de gaz parfait, limites adiabatique et isotherme

[Comparaison à 96 observations sur deux cuves](../validation/transient/e06/cuve/README.md) · [Programme de calcul](../../../back/crates/gazflow-core/examples/vessel_discharge.rs)

Le [module Rust autonome](../../../back/crates/gazflow-core/src/blowdown.rs)
calcule la masse, la température et la pression d’une cuve rigide qui se
vide par une tuyère convergente. Il date la fin du régime sonique et le
premier équilibre de pression. Deux hypothèses thermiques distinctes sont
disponibles, une cuve isolée et une cuve maintenue à sa température
initiale. **Ce banc n’est pas qualifié pour les
accidents.** L’[étude de cuve](../validation/transient/e06/cuve/etude/README.md)
expose les deux hypothèses à section constante dans l’interface, la CLI et
l’API. Le module reste indépendant du solveur de réseau. Le [refus E06](../validation/transient/e06/README.md) reste
en vigueur.

## Cuve adiabatique et loi commune de tuyère

La cuve de volume V est isolée thermiquement. Elle contient un gaz parfait
uniforme, au repos à l’échelle de la cuve, de constante spécifique R et de
rapport γ = cp/cv constants. Le modèle suppose que le mélange et l’équilibre
acoustique interne sont rapides devant la décharge. À la différence du
[stockage isotherme](11-reservoir.md), la température est une inconnue.
Avec q positif vers la sortie, l’enthalpie totale emportée par unité de
masse vaut cp T. Elle inclut déjà l’énergie cinétique du jet à la section
de sortie et le travail de pression.

```text
p V = m R T             U = m cv T = p V/(γ−1)
dm/dt = −q              dU/dt = −q cp T
T/T₀ = (m/m₀)^(γ−1)     p/p₀ = (m/m₀)^γ
```

Le dernier couple de relations s’obtient en insérant U dans dU = cp T dm.
L’indice 0 désigne le début du tronçon. Les transferts du rapport sont les
différences d’inventaires entre les extrémités. Une quadrature distincte
des débits vérifie les bilans.

La section effective A, en m², varie linéairement entre deux valeurs
positives ou nulles. La contre-pression absolue b est constante sur le
tronçon. La tuyère est isentropique et quasi stationnaire. Avec
d = (γ−1)/2 et M le nombre de Mach à la sortie, les
[relations isentropiques](https://www.grc.nasa.gov/www/k-12/airplane/isentrop.html)
et la [loi de débit de la NASA](https://www.grc.nasa.gov/www/k-12/airplane/mflchk.html)
donnent, pour A > 0 et b ≤ p,

```text
r* = (1+d)^(−γ/(γ−1))
M = 1                                      si b/p ≤ r*
M = sqrt(((p/b)^((γ−1)/γ)−1)/d)           sinon
q = A p sqrt(γ/(RT)) M (1+d M²)^(−(1+d)/(2d))
```

Ce rapport critique relie la pression au col à la pression totale dans
la cuve. Pour γ = 1,4, il vaut environ 0,528. Le
[témoin de détente dans un tube](../validation/transient/e06/detente/README.md)
relie la pression sonique au débouché à celle du tube initialement au repos
par un invariant d’onde. Les deux géométries conduisent à des lois distinctes.

### Pourquoi le tube et la cuve donnent-ils deux pressions critiques ?

Dans la cuve, la pression est supposée uniforme en amont de la tuyère.
Dans le [banc de tube isolé](../validation/transient/e06/tube49/README.md),
la propagation de l’onde détermine l’état au débouché. L’azote est
assimilé à un gaz parfait de rapport des capacités thermiques γ = 7/5.
À chaque ouverture, la condition sonique et l’invariant de l’éventail
donnent une célérité égale aux 5/6 de la célérité initiale a₀.
La pression à la lèvre vaut donc (5/6)⁷ de la pression initiale,
soit environ 0,279. Le débit par sortie est constant dans cette fenêtre.

Pour une coupure à la distance b du fond gauche dans un tube de
longueur L, la [commande tube](../../../back/crates/gazflow-study/src/tube.rs)
s’arrête à (216/125) min(b, L − b) / a₀. C’est le premier retour
d’une réflexion à la coupure. Le rapport donne les pressions absolues
en Pa et la masse totale rejetée par les deux sorties en kg.
La [comparaison aux mesures](../validation/transient/e06/tube49/mesures/README.md)
porte sur la seule moitié correspondant au montage expérimental.
Le [calcul avec acier](../validation/transient/e06/tube49/paroi/README.md)
utilise une équation d’état réelle et un bilan thermique distinct.

## Calcul d’un tronçon adiabatique

`Blowdown::new(V, R, γ, p, T)` utilise les unités SI, des pressions absolues
et des températures en K. Les paramètres sont strictement positifs et finis.
La plage retenue, 1,1 ≤ γ ≤ 5/3, reprend celle du témoin en gaz parfait.
`outlet(A, b)` évalue le régime, M, q et la puissance exportée en W.
À section nulle, la tuyère est fermée, même si b > p. Une ouverture
avec b > p est refusée car aucune alimentation par l’aval n’est modélisée.

`advance(segment, max_step_s)` applique un tronçon de durée strictement
positive. Les appels successifs autorisent des sauts de section et des
paliers de contre-pression. Les dates, en secondes depuis le début de
chaque tronçon, sont absentes si le seuil n’est pas rencontré. Une égalité
initiale des pressions vaut 0 s. Une fermeture n’est pas une sortie de
régime par franchissement de pression. En cas d’erreur la cuve conserve
son état antérieur.

On pose Θ(t) = ∫₀ᵗ A(s) ds et n = γ/d. Tant que M = 1, la solution exacte est

```text
B = d sqrt(γ R T₀) (1+d)^(−(1+d)/(2d)) / V
p = p₀ (1+B Θ)^(−n)
Θ* = ((p₀ r*/b)^(1/n) − 1) / B
```

Si le seuil est atteint, on inverse le polynôme du second degré Θ(t)
pour dater la transition. Ensuite ou dès le début en régime subsonique,
on pose Tᵦ = T₀ (b/p₀)^(2/n), température à l’équilibre. L’inconnue
y = √d M élimine la racine du différentiel de pression près de l’arrêt.

```text
χ = Θ sqrt(d γ R Tᵦ) / V
p = b (1+y²)^(n/2)
dy/dχ = −(1+y²)^(1−1/(2d))
```

L’intégrateur de Runge-Kutta classique d’ordre quatre avance sur des
intervalles temporels de durée au plus `max_step_s`, subdivisés pour
limiter Δχ à 0,05. Le calcul refuse plus d’un million d’intervalles
temporels subsoniques par tronçon. Au franchissement de y = 0, une
dichotomie de 55 itérations sur le dernier incrément puis l’inversion
de Θ donnent la date d’égalisation. Le débit reste nul jusqu’à la fin du
tronçon. La dichotomie localise le zéro du pas numérique. Sa résolution
ne borne pas l’erreur d’intégration.

## Cuve isotherme avec apport de chaleur

`IsothermalBlowdown::new(V, R, γ, p, T)` définit une autre expérience
idéale. La paroi fournit instantanément toute la chaleur nécessaire au
maintien de T à sa valeur initiale. La tuyère reste isentropique.
`outlet(A, b)` conserve la même loi. Les unités, le domaine de γ, les
refus et le découpage en tronçons sont identiques. `advance(segment)`
résout la loi intégrée sans pas temporel.

On note Δm = m₀ − m la masse évacuée, Q la chaleur reçue par le gaz
et E la somme des enthalpies totales exportées. Comme T reste constante,
la première loi dans la cuve donne

```text
Δm = V (p₀ − p)/(R T)         E = cp T Δm
U − U₀ = −cv T Δm = Q − E    Q = R T Δm = V (p₀ − p)
```

Le champ `wall_heat_j` donne Q en joules, positif vers la cuve.
`discharged_energy_j` donne E. À stock décroissant, E excède la
perte d’énergie interne du montant fourni par la paroi. La puissance
thermique nécessaire vaut q R T. Ni la température de la paroi ni sa
capacité à fournir cette puissance ne sont déterminées par ce modèle.

En posant S = √(γ R T)/V, le régime sonique obéit à dp/dΘ = −K p.

```text
K = S (1+d)^(−(1+d)/(2d))
p = p₀ exp(−K Θ)
Θ* = ln(p₀ r*/b) / K
```

En régime subsonique, avec y = √d M et p = b (1+y²)^(n/2), on
substitue le débit dans dp/dΘ = −R T q/(V A). Pour Θᵢ et yᵢ à
l’entrée de ce régime, on obtient

```text
α = 1/(γ−1) − 1/2           C = S √d / γ
F(y) = ∫₀ʸ (1+x²)^α dx
F(y) = F(yᵢ) − C (Θ − Θᵢ)
```

L’égalisation survient à Θ = Θᵢ + F(yᵢ)/C. Avant ce seuil, F croît
strictement et l’inversion sur [0, yᵢ] se fait par 55 dichotomies. La
relation intégrale est exacte. L’évaluation en double précision emploie
la série binomiale intégrée, de terme `binom(α,k) y^(2k+1)/(2k+1)`.
Pour les γ admis, 1 ≤ α ≤ 9,5 et y² ≤ 1/3. À partir de k = 10, le
rapport absolu de deux termes successifs vaut au plus 1/3. Le calcul
retient au plus k = 48 et s’arrête plus tôt si le numérateur du terme
est inférieur en valeur absolue à l’epsilon machine fois la somme.

## Vérification interne

```sh
docker compose run --rm --no-deps back cargo test -p gazflow-core --test blowdown -- --nocapture
```

En adiabatique, les [tests](../../../back/crates/gazflow-core/tests/blowdown.rs) confrontent
la décharge sonique pour γ = 7/5 aux puissances entières −5, −2 et −7 de
1+B Θ pour m, T et p. En régime subsonique pour γ = 3/2, la primitive de
−dχ/dy vaut y + y³/3. Le calcul impose un passage de y = 0,4 à 0,2 en une
seconde, avec b = 100 kPa, V = 1 m³, R = 300 J/(kg·K) et Tᵦ = 288 K.
La pression finale exacte vaut 112 486,4 Pa. Le rapport d’erreurs entre
deux résolutions successives doit rester entre 13 et 19.

| Pas sur une seconde | Erreur absolue sur p (Pa) |
| ---: | ---: |
| 8 | 1,011 × 10⁻⁴ |
| 16 | 6,248 × 10⁻⁶ |
| 32 | 3,884 × 10⁻⁷ |
| 64 | 2,424 × 10⁻⁸ |

Deux rampes opposées contrôlent les dates des deux transitions par la même
primitive. Une quadrature composite de Simpson des débits de masse et
d’énergie sur 1 024 intervalles vérifie les transferts à 10⁻⁸ en relatif
pour γ = 1,1, 1,35 et 5/3. Les autres contrôles couvrent la continuité au
seuil critique, la fermeture, la reprise après baisse de b et les refus.

En isotherme, les tests vérifient l’exponentielle sonique, les deux dates
de transition à γ = 7/5 et le premier principe à 10⁻¹⁴ en relatif. Deux
primitives indépendantes contrôlent le cas polynomial et un cas à exposant
non entier.

```text
γ = 7/5   F(y) = y + 2y³/3 + y⁵/5
γ = 3/2   F(y) = [y √(1+y²) (5+2y²) + 3 asinh(y)] / 8
```

Pour γ valant 1,1, 1,24, 1,35, 1,4 et 5/3, la pression finale et la chaleur calculées
par un tronçon et celles de vingt sous-tronçons de la même rampe
concordent à 10⁻¹³ en relatif. La reprise avec une autre contre-pression,
l’arrêt du flux à l’équilibre, la fermeture et le refus du reflux sont
aussi testés en isotherme.

Ces seuils vérifient les équations choisies. Ils n’ont aucune portée
expérimentale. Les deux modèles ignorent la dynamique thermique de la
paroi, les ondes internes, l’ouverture
réelle d’un disque, les pertes de charge, les chocs, le jet extérieur, les
gaz réels et les changements de phase. Ils ne vérifient pas que les conditions
de mélange et de quasi-stationnarité sont remplies. Une confrontation
expérimentale indépendante et une revue d’expert restent nécessaires.
