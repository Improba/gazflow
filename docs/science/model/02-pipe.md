# Conduites et organes passifs isothermes

Les inconnues locales sont les pressions absolues aux deux extrémités, en Pa, et le débit massique signé `ṁ`, en kg/s. Le signe positif suit l’orientation du lien. L’assemblage stationnaire utilise une maille par conduite par défaut. Un raffinement répartit la longueur et le dénivelé entre les mailles et conserve un débit uniforme. [Plan noyau v2, §4.2, §4.3 et §5.1](../../plans/plan-noyau-v2.md)

## Quantité de mouvement dans une maille

Pour le frottement et la gravité, la [maille hydraulique](../../../back/crates/gazflow-core/src/elements/pipe.rs)
évalue la masse volumique à la pression `p_m` donnée par `PipeCell::property_pressure`.

```text
p_m = (2/3) · [p₁ + p₂ − p₁p₂ / (p₁ + p₂)].
χ = p_m / ρ(p_m, T, composition).
```

Pour deux pressions égales, `p_m` reprend leur valeur commune. En général,
`p_m − (p₁ + p₂)/2 = (p₁ − p₂)² / [6(p₁ + p₂)]`. L’écart est positif
dès qu’il existe une différence de pression. Le code forme toujours `χ`
à partir de la densité, y compris lorsque la [table](01-gas.md) interpole
séparément la compressibilité et la densité.

Le terme gravitaire est intégré sur la pente de la maille avec `χ` constant et
`g_0 = 9,80665 m/s²`. En notant `A = πD²/4`, le résidu en Pa² est

```text
F = p₁² − exp(s)p₂² − χ L_e g(ṁ) ṁ / (D A² η²),
s = 2 g_0 (h₂ − h₁) / χ,
L_e = L expm1(s)/s.
```

Le code forme `p₁² − p₂²` comme `(p₁−p₂)(p₁+p₂)` et calcule le complément gravitaire avec `expm1`. Une série jusqu’au terme d’ordre quatre donne `expm1(s)/s` pour `|s| < 10⁻⁶`, y compris sa limite 1 à pente nulle. À débit nul, `p₂ = p₁ exp(−s/2)`. Les mailles se composent exactement à `χ` et frottement constants, donc notamment avec le gaz idéal à température et viscosité fixes pour une pente uniforme. Avec un gaz réel, chaque maille réévalue ses propriétés. [Accélération conventionnelle de la pesanteur, 3e CGPM](https://www.bipm.org/en/committees/cg/cgpm/3-1901/resolution-2)

### Transport convectif optionnel

L’option `model_options.convective_term` est désactivée par défaut. Quand elle est activée en stationnaire, la maille retranche à `F` le terme

```text
2 p̄ L_e / (A² L) · (ṁ²/ρ₂ − ṁ²/ρ₁),
p̄ = (p₁ + p₂)/2,  ρᵢ = ρ(pᵢ, T, composition).
```

Cette expression est celle de la boîte inertielle convective à dérivée temporelle nulle et à débit uniforme. Pour un démarrage depuis un calcul stationnaire, conserver la même option, le même maillage et les mêmes données physiques dans les deux régimes. L’API applique automatiquement l’option du transitoire au calcul de son état initial. Les mailles transitoires explicitement déclarées quasi stationnaires suivent leur loi algébrique sans convection.

Sur la conduite horizontale de référence (1 km, diamètre 0,8 m, gaz idéal à 300 K, entrée à 30 bar absolus), l’option change la pression de sortie de moins de 0,002 Pa à 10 kg/s, soit environ 1 m/s. À 450 kg/s, avec des mailles de 100 m, la pression de sortie est à moins de 1 Pa d’une intégration indépendante de l’équation différentielle stationnaire. Le premier pas inertiel à conditions constantes conserve les pressions à 10⁻⁵ Pa et les débits à 10⁻⁹ kg/s près. [Essais stationnaires et transitoires](../../../back/crates/gazflow-core/tests/steady_convection.rs)

## Frottement, viscosité et sorties

Pour les [lois dynamiques](../../../back/crates/gazflow-core/src/elements/friction.rs),
`Re = 4|ṁ|/(πDμ)`. La loi turbulente par défaut est Colebrook-White.

Le frottement de Darcy est évalué sous la forme `g(ṁ) = λ|ṁ|`. Jusqu’à `Re = 2000`, `g = 16πDμ` découle de Hagen-Poiseuille. Le produit `gṁ` est donc exactement linéaire et dérivable au voisinage du débit nul. Entre `Re = 2000` et 4000, le raccord quintique `6t⁵ − 15t⁴ + 10t³`, avec `t = (Re − 2000)/2000`, mélange les valeurs laminaire et turbulente de `g`. Le poids, sa pente et sa courbure se raccordent aux deux extrémités. L’efficacité `η` divise le coefficient par `η²`. [Plan noyau v2, §4.2](../../plans/plan-noyau-v2.md#42-conduite-régime-permanent)

Dans la branche turbulente, [Colebrook-White](../../../back/crates/gazflow-core/src/elements/friction.rs) utilise cinq itérations de Newton en `1/√λ` initialisées par Hofer. En scalaire, si deux itérés successifs sont identiques bit pour bit, appliquer de nouveau la même fonction reproduirait la même valeur. Le calcul s’arrête alors sans tolérance supplémentaire. La différentiation automatique conserve toujours les cinq itérations, car l’égalité des valeurs ne suffit pas pour les dérivées. Hofer peut aussi servir de fermeture explicite. Nikuradse utilise la limite pleinement rugueuse de Colebrook, qui demande une rugosité positive. La variante de recoupement pandapipes 0.12.0 ajoute à `64/Re` le terme gaz `[2 log₁₀(D/k) + 1,14]⁻²`. Le facteur de Darcy constant est disponible pour les références analytiques. [Colebrook](https://doi.org/10.1680/ijoti.1939.13150) · [Pambour et al., équations 8 et 9](https://pure.rug.nl/ws/portalfiles/portal/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=6) · [Source de pandapipes 0.12.0](https://github.com/e2nIEE/pandapipes/blob/v0.12.0/src/pandapipes/pf/derivative_toolbox.py#L75-L81)

Les branches `Constant`, `Frictionless` et `PandapipesNikuradse` s’appliquent
sur toute la plage de débits sans raccord quintique. La première donne
`g = λ|ṁ|` avec `λ` prescrit, la deuxième `g = 0`. La troisième additionne
les contributions laminaire et rugueuse à tout Reynolds.

Les tests comparent la solution au résidu implicite de Colebrook et aux deux lectures graphiques publiées par Moody. Ils vérifient séparément les dérivées aux deux raccords. [Moody, exemples 1 et 2](https://ocw.camins.upc.edu/materials_guia/250336/2020/MoodyLFpaper1944.pdf#page=4)

L’évaluation dérivable de la viscosité utilise la densité de l’EOS. En évaluation directe, Newton utilise la dérivée de densité renvoyée par l’EOS. L’évaluation d’ordre deux d’une EOS externe approxime la courbure à partir de cette dérivée, par différences centrées sur `p_m ± p_m·ε_machine^(1/3)`. Elle demande deux états supplémentaires dans le domaine. Une table configurée fournit la pente et la courbure de son interpolant avec la composition correspondante. [Modèles gaz et transport](01-gas.md)

Les [diagnostics de maille](../../../back/crates/gazflow-core/src/assembly/system/results.rs)
utilisent le débit stationnaire ou, en transitoire, la moyenne signée
`(ṁ₁ + ṁ₂)/2`. La densité, la viscosité, le Reynolds, le facteur de Darcy
effectif, la vitesse signée et le Mach absolu sont évalués à `p_m`.
Le Mach emploie la vitesse du son fournie par l’EOS. Le facteur singulier
est absent à débit nul ou lorsque `g/|ṁ|` dépasse la plage numérique.
Le produit de frottement reste fini.

Les avertissements sur le seuil de vitesse déclaré et sur un Mach supérieur
à 0,2 utilisent le même débit de diagnostic, avec les propriétés recalculées
à `min(p₁, p₂)`. Une alerte peut donc accompagner un Mach publié inférieur
à 0,2. Quand les débits de port diffèrent, ces contrôles ne bornent pas
les deux vitesses de port. Le contrôle de Courant emploie, lui, chaque débit
de port et la célérité isotherme.

## Organes à état fixé

Une vanne ouverte et un shortPipe imposent la même pression aux deux extrémités. Une vanne fermée impose un débit nul. Leurs états sont fournis à l’assemblage.

Pour un coefficient de traînée sans dimension `ζ`, la chute locale est `ζṁ√(ṁ²+ε²)/(2ρ_amont A²)`. L’amont suit le signe du débit. Le lissage utilise `ε = 10⁻¹⁰ ṁ_ref`. À `|ṁ| ≥ 10⁻⁶ ṁ_ref`, la variation relative du module est au plus `5 × 10⁻⁹`. La perte vaut exactement zéro quand `ṁ = 0`.

La [résistance à perte fixe](../../../back/crates/gazflow-core/src/elements/passive.rs) de GasLib a pour module la pression déclarée `ξ`, en Pa. Elle suit le sens de l’écoulement. Le noyau régularise le signe dans le résidu `Δp − ξ·ṁ/√(ṁ²+ε²)`, avec le même `ε = 1e-10·ṁ_ref` que la résistance en `ζ`. À débit nul, `Δp = 0`. Une antenne sans demande prend la pression de la source quel que soit le sens de l’arc, et aucune pression ne dépend de l’orientation. Dès `|ṁ| ≥ 1e-6·ṁ_ref`, la perte vaut `ξ` à `5e-9` près en relatif. La dérivée en débit est non nulle près de zéro (`−ξ/ε` à l’origine) et nulle en pratique au-delà. Le rang structurel ignore cette dérivée. Une perte fixe entre deux frontières de pression laisse le débit indéterminé et reste signalée comme mal posée. [Description GasLib des résistances](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10) · [Tasseff et al., équations 10a et 10b](https://doi.org/10.1016/j.compchemeng.2022.108032)

Les [pertes terminales des régulateurs](03-elements.md#régulateur-en-service)
suivent leur propre loi de fermeture.

## Maille transitoire isotherme

La [maille boîte](../../../back/crates/gazflow-core/src/transient/pipe.rs)
porte une pression absolue et un débit massique orienté à chacun des
deux ports. Pour une maille de longueur `Δx`, le stock en kg et le résidu
d’Euler implicite en kg/s valent

```text
ρ₁ = ρ(p₁, T, composition)       ρ₂ = ρ(p₂, T, composition)
M = A Δx (ρ₁ + ρ₂) / 2
F_masse = (Mⁿ⁺¹ − Mⁿ)/Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0
```

`PipeHistory::linepack_kg` additionne deux demi-volumes. Le bilan conserve
les densités acceptées à l’étape précédente. Si les mailles adjacentes
transportent des gaz différents, le même point de pression peut porter
deux densités historiques, une pour chaque côté de l’interface. [Forme boîte et conditions de ports, Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0)

### Report du défaut de masse

Une continuité résolue près de l’arrondi laisse un défaut minuscule à chaque
pas. Des défauts de même signe s’ajoutent sur des centaines de pas. Quand la
tolérance de continuité vaut au plus 64 epsilon machine et que la composition
n’est pas suivie, chaque maille conserve le défaut `Dⁿ`, en kg, laissé par les
densités et les débits publiés. Pour Euler implicite,

```text
F_masse = (Mⁿ⁺¹ − Mⁿ + Dⁿ)/Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0
Dⁿ⁺¹ = Mⁿ⁺¹ − Mⁿ + Dⁿ + Δt (ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹)
```

`D` cumule le défaut depuis le départ et le pas suivant l’absorbe. Avec
TR-BDF2, il suit la même combinaison d’états passés que la masse. Il fait
partie de l’état de reprise (`pipe_mass_defect_kg`). Avec les autres
tolérances ou avec le suivi de la composition, `D` est absent et l’équation
reste celle du paragraphe précédent. [Essai sur 582 nœuds](../validation/planning/report55/README.md)
· [Test](../../../back/crates/gazflow-core/tests/transient_mass_carry.rs)

La [comparaison TransHyDE](../validation/transhyde/README.md) distingue
la sensibilité de `ρ(p_m)`, le [stock à deux ports](../../../back/crates/gazflow-core/examples/transhyde_stock.rs)
et la [pression d’extrémité](../../../back/crates/gazflow-core/examples/transhyde_pressure.rs).
Le calcul de stock impose les états terminaux et normalise par un scénario
de référence. Le calcul de pression résout `PipeCell::residual = 0` sur
une conduite horizontale équivalente, en H₂ pur à 283,15 K avec GERG et
`λ = 0,01`. La longueur équivalente est ajustée par conduite sur le cas 3.
Le cas 2 sert à comparer la seconde pression. Ces comparaisons locales laissent hors de leur périmètre le couplage
du réseau et l’intégration en temps.

Pour Euler implicite, `Δṁᵢ = ṁᵢⁿ⁺¹ − ṁᵢⁿ` est une variation de débit
en kg/s. Dans le résidu stationnaire `F`, on remplace `L` par `Δx` et
`g(ṁ) ṁ` par `[g(ṁ₁) ṁ₁ + g(ṁ₂) ṁ₂]/2`. Les deux contributions utilisent
la viscosité à `p_m`. En appelant `F_ports` le résultat, la boîte inertielle
s’écrit

```text
p̄ = (p₁ + p₂)/2            Δx_e = Δx expm1(s)/s
I = p̄ Δx_e / A
F_mouvement = F_ports − I (Δṁ₁ + Δṁ₂)/Δt
              − C 2 I (ṁ₂²/ρ₂ − ṁ₁²/ρ₁)/(A Δx) = 0
```

Le coefficient `C` vaut un avec convection et zéro sinon. Hors valeurs
historiques des débits, tous les termes sont évalués au nouvel instant.
À débit uniforme et constant, le résidu rejoint la loi stationnaire
avec la même option de convection. [Équations du plan §4.3](../../plans/plan-noyau-v2.md#43-conduite-régime-transitoire-euler-isotherme)

Par défaut, toutes les conduites conservent l’inertie.
L’option du noyau [`TransientConfig::quasi_steady_below_m`](../../../back/crates/gazflow-core/src/transient/study.rs)
réserve la perte de charge algébrique aux conduites d’une seule maille de
longueur inférieure ou égale au seuil. Ces conduites conservent leur stock. Le modèle sans frottement est une fermeture distincte pour les références acoustiques. Les essais locaux vérifient l'inertie, le stockage, l'orientation avec ou sans transport convectif et la limite stationnaire sur une conduite inclinée. [ADR du stockage](../../architecture/adr/l6-stockage-conduites-courtes.md) · [Oracles locaux](../../../back/crates/gazflow-core/tests/transient_box.rs)

La célérité isotherme de la boîte est
`c_T = [(∂ρ/∂p)_(T,x)]^(-1/2)`. La continuité et la quantité de mouvement
donnent les caractéristiques `±c_T` sans transport convectif et
`u ± c_T` avec transport convectif. Pour le pas implicite, le calcul
requiert à chaque maille une durée strictement supérieure à
`Δx / (2 min|λ|)`, où le minimum porte sur les deux vitesses
caractéristiques aux deux ports. Le contrôle exige `|u| < c_T` à chaque port,
même lorsque la convection est désactivée. Une maille à quantité de mouvement
algébrique suit le bilan de stockage, sans caractéristique d'onde propre.
[Kolb, Lang et Bales](https://link.springer.com/article/10.1007/s11075-009-9287-y) · [Qualification acoustique](../validation/transient/l6-synthetic.md)

### Stockage isentropique des transitoires rapides

Le stockage isotherme `ρ(p, T_réf)` est le bon modèle d'une journée
d'exploitation : la pression varie lentement et le gaz échange sa chaleur
avec la paroi et le sol. Lors d'une fermeture ou d'une ouverture brusque,
le gaz est comprimé ou détendu plus vite qu'il n'échange : la compression
est adiabatique et la célérité vraie est `c_s = (∂p/∂ρ)_s^(1/2)`. Pour le
méthane GERG à 288,15 K, `c_s/c_T` vaut 1,20 à 40 bar (430 contre 357 m/s),
1,26 à 70 bar (427 contre 339 m/s) et 1,32 à 100 bar (433 contre 328 m/s). La surpression de Joukowsky `ρ c Δv` et les temps d'aller-retour
`2L/c` en dépendent dans la même proportion.

L'option `model_options.pipe_storage: isentropic` change la seule masse
volumique du terme de stockage (et du flux convectif quand il est actif).
Chaque point de conduite reçoit, au premier pas, une origine `p_réf` égale
à sa pression de départ. Sa masse volumique de stockage est celle de
l'isentrope du gaz réel qui passe par `(p_réf, T_réf)` :

```text
dT/dp |_s = −T (∂ρ/∂T)_p / (ρ² c_p)            T(p_réf) = T_réf
ρ_s(p) = ρ_T(p_réf) + [ρ(p, T_s(p)) − ρ(p_réf, T_réf)]
dρ_s/dp = (∂ρ/∂p)_T + (∂ρ/∂T)_p dT/dp |_s = 1/c_s²
```

La température est intégrée en `ln p` par Runge-Kutta d'ordre 4, par pas
de 0,02 au plus, avec les dérivées de l'EOS ; en gaz parfait l'écart à la
loi exacte `T ∝ p^(R/c_p)` est de 5·10⁻¹³ entre 70 et 40 bar, et en GERG
l'entropie reste constante à 10⁻⁶ J/(kg·K) près de 20 à 120 bar.
`ρ_T(p_réf)` est lue comme en isotherme, si bien qu'à sa pression d'origine
un point garde au bit près la masse volumique de l'état de départ : un
régime permanent reste permanent. `ρ_s` est une fonction d'état du point ;
le schéma garde la même forme conservative, l'historique conserve les
masses volumiques mémorisées et le jacobien est obtenu par nombres duaux,
avec la pente `1/c_s²`. Les origines sont enregistrées dans l'état de
reprise (`pipe_isentropic_reference_pa_abs`) et ne changent plus. La
fermeture de quantité de mouvement (frottement, gravité, inertie) garde la
température de référence. [Stockage isentropique](../../../back/crates/gazflow-core/src/elements/pipe/isentropic.rs)
· [Essais de fermeture brusque](../../../back/crates/gazflow-core/tests/transient_isentropic_storage.rs)

Sur une conduite sans frottement de 2 km, DN500, méthane GERG à 70 bar et
288,15 K, débit de 20 kg/s fermé d'un coup à l'aval, 40 mailles, Courant 2 :

| Stockage | c (m/s) | Saut à la paroi (Pa) | `ρ c Δv` (Pa) | Retour `2L/c` mesuré (s) | `2L/c` (s) |
|---|---|---|---|---|---|
| Isotherme | 339,31 (c_T) | 34 553 | 34 562 | 11,92 | 11,79 |
| Isentropique | 427,09 (c_s) | 43 528 | 43 503 | 9,46 | 9,37 |

Les écarts au saut théorique sont de −0,03 % et +0,06 % ; le retour est
mesuré à mieux d'une demi-maille par traversée. Avec une tolérance de
continuité à l'arrondi, le défaut cumulé de bilan reste sous 1,2·10⁻¹⁶ du stock.

**Quand choisir l'option.** Pour une manœuvre rapide (fermeture, ouverture,
démarrage ou arrêt brusque), sur un horizon de l'ordre de quelques
allers-retours d'onde, et au plus de quelques minutes. L'origine fixe de
chaque point ne relaxe jamais vers le sol : une variation de pression
durable de Δp laisse un écart de température de `(∂T/∂p)_s Δp`, soit
1,8 K par bar à 40 bar et 1,1 K par bar à 70 bar pour le méthane, que le gaz réel effacerait en quelques minutes en
écoulement (film de quelques centaines de W/(m²·K)) et en quelques dizaines
de minutes au repos. Au-delà, le stockage isotherme redevient le meilleur
des deux. **Ce que l'option ne couvre pas** : le couplage avec la thermique
transitoire, refusé parce que le transport des lots ajoute déjà le travail
de pression avec un pas de retard (il faudrait la réponse
`(∂T/∂p)_s (p − pⁿ)` dans le pas hydraulique, puis la relaxation par le
pas thermique) ; l'advection de l'entropie, puisque l'origine est attachée
au point et non au gaz ; l'échange de chaleur pendant le transitoire ; les
ruptures et écoulements critiques, hors du domaine du réseau. L'option est
sans effet en régime permanent.

## Volumes finis caractéristiques sur une conduite isolée

Le [module expérimental `characteristic_pipe`](../../../back/crates/gazflow-core/src/transient/characteristic_pipe.rs) étudie
la propagation et une fermeture amont dans une conduite horizontale de
section constante, initialement au repos à la pression absolue `p₀`.
L'aval est une paroi imperméable. L'amont impose une pression affine par
morceaux puis, si l'appelant le demande, devient une paroi imperméable.
Le module ne prend en charge ni le couplage aux nœuds du réseau, ni la
détection des événements, ni le choix du pas. La [commande `gazflow-pipe`](../validation/transient/ondes/suivi/commande.md)
organise les pas et la fermeture. Le [suivi du front](../validation/transient/ondes/suivi/README.md)
documente séparément les contrôles numériques des six cas R03 et le
dépassement de la limite physique aval. Ces essais ne qualifient pas
le solveur implicite de réseau.

### Modèle et unités

Pour un gaz parfait isotherme, on pose `c² = Rₛ T`, `ρ = p/c²`,
`A = πD²/4`, `Z = c/A` et `p′ = p − p₀`. Le débit massique `q` est positif
vers l'aval. Ici `Z` est une impédance en Pa·s/kg, distincte du facteur
de compressibilité du gaz. En l'absence de convection et de gravité, les équations sont

```text
∂ₜp′ + (c²/A) ∂ₓq = 0
∂ₜq  + A ∂ₓp′     = −ν(q,ρ) q
ν(q,ρ) = g(q)/(2 D A ρ)
```

La viscosité de Lee, Gonzalez et Eakin emploie la masse molaire du méthane
pur, indépendamment de la constante spécifique fournie pour l'équation
d'état. La fermeture de Darcy du noyau donne `g = 16πDμ` en laminaire,
`g = λ|q|` en turbulent, avec raccord quintique entre 2 000 et 4 000 en
Reynolds et `λ = [2 log₁₀(3,7 D/k)]⁻²` pour la rugosité `k`. L'efficacité
vaut un. L'option sans frottement annule le second membre.

### Transport et fermeture

Chaque maille de largeur `Δx` conserve les moyennes des invariants
`R = p′ + Zq` et `L = p′ − Zq`, transportés respectivement à `+c` et `−c`.
Pour un pas de durée `h`, deux relaxations de durée `τ = h/2` encadrent le
transport. À densité constante, on prédit `qₘ = q exp(−τ ν(q,ρ)/2)` puis
on applique `q⁺ = q exp(−τ ν(qₘ,ρ))`. Les corrections opposées de `R` et
`L` laissent la pression moyenne inchangée à l'arrondi près.

Dans les coordonnées en largeurs de maille, la reconstruction est affine
de pente minmod entre voisins, constante aux deux extrémités. À la
fermeture, un seul front se déplace sur le trajet aller-retour déplié,
modulo `2N`. Si sa position interne `w` vérifie `0 < w < 1` et que les
deux différences successives `a, b` sont de même signe strict, la maille
de moyenne `v` prend deux valeurs constantes

```text
J = signe(a) min(|a|/(1−w), |b|/w)
v_g = v − (1−w)J
v_d = v + wJ
```

Leur moyenne pondérée vaut `v` et chaque état reste entre la moyenne et
son voisin. À la paroi, la famille opposée fournit le voisin réfléchi.

À chaque face `j`, avec `u = ch/Δx`, on intègre `R` sur `[j−u,j]`
et `L` sur `[j,j+u]`. Les prolongements aux parois échangent les familles.
À pression imposée, `R = 2 p′_amont − L` et l'intégrale de la commande
affine est exacte sur la portion du pas concernée. Les sommes cumulées
compensées des moyennes et les intégrales des deux portions de maille
éventuelles donnent un coût et une mémoire en `O(N)` par pas pour le
transport, quel que soit `u`. La recherche du segment de commande est
dichotomique.

### Bilan et traces

Soient `F⁺, F⁻` ces intégrales et `K = A Δx/c²`. Le transfert signé
`Φⱼ = K (F⁺ⱼ − F⁻ⱼ)/2` est une masse en kg. Les deux mailles adjacentes
partagent le même transfert. L'évolution de chaque moyenne vérifie

```text
Rᵢ⁺ = Rᵢ + F⁺ᵢ − F⁺ᵢ₊₁
Lᵢ⁺ = Lᵢ + F⁻ᵢ₊₁ − F⁻ᵢ
Mᵢ = K (p₀ + (Rᵢ + Lᵢ)/2)
ΔMᵢ = Φᵢ − Φᵢ₊₁
```

Le bilan local publié est le maximum des valeurs absolues des résidus
de cette dernière égalité, relaxations comprises. Le bilan global est
signé, `ΔM − Φ₀ + Φ_N`, avec le stock recalculé à partir des états.
Aucune correction de stock n'est appliquée.

Les pressions de port sont absolues en Pa. Les traces incidentes de fin
de pas proviennent de la reconstruction après la première relaxation.
À une discontinuité, la limite temporelle gauche correspond à la limite
spatiale gauche en `u` pour `L` et droite en `N−u` pour `R`. Le débit
instantané amont est `(p′_amont − L_incident)/Z` en kg/s. Il ne sert pas
à calculer les transferts intégrés. Les champs par maille rendus par
`fields()` sont la pression **relative** moyenne en Pa et le débit moyen
en kg/s après les deux relaxations.

### Domaine numérique et contrôles

Le maillage uniforme contient de 1 à 262 144 mailles. Les grandeurs
physiques doivent être finies et positives, avec `0 < k < D`. La commande
commence par `[0,p₀]` et comprend au moins un second point à temps
strictement supérieur. Les temps sont strictement croissants. Chaque pas
résoluble doit vérifier `0 < u < N`. Tant que la conduite est ouverte,
l'appelant doit atteindre chaque nœud de commande sans le dépasser et
rester dans le domaine couvert. Pour publier la trace ouverte à la date
de fermeture, il termine le pas à cette date puis demande la fermeture
dès le début du pas suivant. Une réouverture est refusée.

Les contrôles portent sur les états moyens et les traces calculées en fin
de transport. Les deux conditions `p₀ + R > 0` et `p₀ + L > 0` imposent
une pression positive et un écoulement subsonique. Un refus de pas
préserve le dernier état accepté. Ces contrôles ne certifient pas les
extrema entre deux observations.

Les tests du module vérifient entre autres la projection d'une rampe,
l'aller-retour d'une impulsion à grand nombre de Courant entier et les
traces de part et d'autre d'un saut. Pour la relaxation seule en régime
turbulent à densité constante, la solution est
`q(t) = q₀/(1 + λ|q₀| t/(2 D A ρ))`. Avec `D = 0,8 m`, `k = 10⁻⁵ m`,
`ρ = 18,75 kg/m³` et `q₀ = ±1 kg/s`, on obtient
`q(20 s) = ±0,98904492956835765 kg/s`. Le test vérifie la conservation
de pression et du signe, la décroissance du module et la division de
l'erreur par au moins deux à chaque doublement de 16 à 128 étapes.

## Historique des cellules et tableaux de Newton en transitoire

Dans le [solveur du réseau](../../../back/crates/gazflow-core/src/assembly/system/transient.rs), le point de départ de Newton tient compte des nouvelles pressions fixées et de la
mise à l’échelle. Le terme historique utilise les pressions absolues en
Pa de l’état précédent, recueillies lors de la validation des points de
conduite avec les masses volumiques et les débits. L’étage BDF valide
aussi l’état antérieur sur la grille et les groupes de pression de
l’étage courant. Les termes trapézoïdaux gardent l’ordre des cellules.

Le [plan des équations transitoires](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
repère directement les lignes de continuité par un indicateur par équation.
Cela inclut les pressions intérieures et les lignes de sortie ajoutées après
les commandes des stations. Le rapport parcourt les lignes dans le même ordre
et conserve les normalisations, les seuils et le choix de la pire équation.

Les deux tableaux d’évaluation de Newton ne sont réutilisés que pour un
assemblage entièrement constitué de cellules actives en boîte et le même
objet de disposition partagé. À dimension égale, une reconstruction
invalide les tableaux. Les sauvegardes de branche C12 ne les recopient
pas. Les [tests de réutilisation](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
confrontent les résidus, les dérivées et le bilan aux calculs avec
tableaux neufs. Les relevés successifs figurent dans les [campagnes D14](../validation/benchmarks/d14-full-networks/README.md).

Pour un gaz homogène à table isotherme fixe, une évaluation avec dérivées
conserve les densités, le terme spatial, la section et le facteur d’inertie.
Le résidu scalaire peut les relire sur le même maillage si les deux pressions
et les deux débits en unités SI sont identiques bit pour bit. Le terme
historique du trapèze exige aussi l’identité des deux densités stockées.
Les termes temporels, les normalisations et les dérivées sont recalculés.
Un champ local de gaz, un nouveau maillage ou une reprise C12 impose un
calcul neuf. La [mesure du réemploi](../validation/benchmarks/d14-full-networks/reemploi.md)
concerne la configuration à stations en dérivation forcée.
