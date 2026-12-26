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
de port et la célérité de la loi de stockage (`c_T` en isotherme, `c_s` sinon).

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

### Stockage à relaxation thermique

Le stockage isotherme `ρ(p, T_réf)` convient à une journée d'exploitation :
la pression varie lentement et le gaz échange sa chaleur avec la paroi. Lors
d'une fermeture ou d'une ouverture brusque, le gaz est comprimé ou détendu
plus vite qu'il n'échange : la compression est adiabatique et la célérité
vraie est `c_s = (∂p/∂ρ)_s^(1/2)`. Pour le méthane GERG à 288,15 K, `c_s/c_T`
vaut 1,20 à 40 bar (430 contre 357 m/s), 1,26 à 70 bar (427 contre 339 m/s)
et 1,32 à 100 bar (433 contre 328 m/s). La surpression de Joukowsky `ρ c Δv`
et les temps d'aller-retour `2L/c` en dépendent dans la même proportion.

La loi par défaut, `model_options.pipe_storage: thermal_relaxation`, donne
les deux limites avec une seule physique, sans réglage ; `isothermal` reste
disponible comme fermeture de référence. Avec la thermique couplée, la même
relaxation suit l'échange du modèle thermique de l'étude
([ci-dessous](#thermique-couplée)). Chaque côté de maille porte
un écart de température `θ = T_gaz − T_réf`, état de reprise
(`pipe_cell_temperature_offset_k`, une paire par maille, nulle au départ
permanent). L'énergie du gaz à faible Mach, sans dissipation ni advection
de `θ`, avec une paroi tenue à `T_réf`, donne

```text
dθ/dt = κ_s dp/dt − θ/τ          κ_s = (∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)
ρ_stock = ρ(p, T_réf + θ)
```

Pour `τ → ∞`, `θ` suit l'isentrope et la pente de stockage vaut `1/c_s²` ;
pour `τ → 0`, `θ = 0` et la pente vaut `1/c_T²`. La fermeture de quantité
de mouvement (frottement, gravité, inertie) garde la température de
référence ; la masse volumique de stockage entre aussi dans le flux
convectif quand il est actif.

**Discrétisation.** Sur un étage implicite dont l'instant est à `Δt` de
l'état accepté `(p⁰, θ⁰)` qui lui fournit son historique, l'étage emploie

```text
E = exp(−Δt/τ)        G = (1 − E) τ/Δt     (G → 1 si Δt ≪ τ, G → τ/Δt si Δt ≫ τ)
θ(p) = E θ⁰ + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
```

Pour une rampe linéaire de pression, `E θ⁰ + G κ (p − p⁰)` est la solution
exacte à `κ` constant. Le terme en `κ′` ne l'est que dans la limite
adiabatique : à `κ` affine en `p`, la solution exacte lui donne le
coefficient `(1 − G) τ/Δt` au lieu de `½ G`. Les deux valent `½` pour
`Δt ≪ τ` ; pour `Δt ≫ τ`, `½ G` en vaut la moitié. Rapporté au terme
linéaire, l'écart vaut au plus `½ |κ′/κ| |p − p⁰|` (0,8 % de ce terme à
`Δt = τ/10`, 8 % à `Δt = τ`, 40 % à `Δt = 10 τ`), soit, pour le méthane
(`|κ′/κ| ≈ 0,7/p`), moins de `0,35 |p − p⁰|/p⁰` de l'écart créé sur l'étage ;
quand `Δt ≫ τ`, cet écart est lui-même réduit d'un facteur `τ/Δt`.
Relevé du 25 décembre 2026, sans changement du code.

`κ`, `τ` et `κ′ = dκ/dp` le long de l'isentrope (différence avant, un état
de l'EOS de plus) sont évalués une fois par côté de maille et par étage à
`(p⁰, T_réf + θ⁰)`, pas à chaque itération de Newton. `E` et `G` emploient
`expm1` et leurs limites exactes (`τ = ∞` : `E = G = 1` ; `τ = 0` :
`E = G = 0`). La durée `Δt` est celle qui sépare l'état d'historique de
l'instant de l'étage : `Δt` en Euler ; en TR-BDF2, les deux étages reçoivent
le poids `γΔt/2`, mais le trapèze va de `tⁿ` à `tⁿ + γΔt` (`2 × γΔt/2`) et
l'étage BDF de l'état intermédiaire à `tⁿ + Δt` (`(1 − γ)Δt = √2 × γΔt/2`)
([`StageScheme::elapsed_seconds`](../../../back/crates/gazflow-core/src/transient/integrator.rs)).
L'écart est ainsi intégré par un schéma exponentiel propre, distinct de la
combinaison TR-BDF2 qui porte sur les masses volumiques mémorisées.

Dans Newton, `ρ(p) = ρ(p, T_réf + θ(p))` et
`dρ/dp = (∂ρ/∂p)_T + (∂ρ/∂T)_p dθ/dp`, par nombres duaux ; la courbure d'ordre
deux est une différence centrée de cette pente. Sans table, un seul état de
l'EOS par port et par évaluation suffit. Avec une table isotherme liée, la
valeur est `ρ_table(p) + [ρ(p, T_réf + θ) − ρ(p, T_réf)]`, deux états de
l'EOS, pour rester cohérente avec l'interpolant. Lorsque `θ(p)` vaut
exactement zéro (départ permanent à pression inchangée, ou `G = E = 0`),
la valeur est au bit près celle du stockage isotherme : un régime permanent
reste permanent. À l'acceptation, `θ(pⁿ⁺¹)` est rangé dans l'état ; la masse
volumique mémorisée est celle de ce `θ`, si bien qu'une reprise relit les
mêmes bits. Pour un gaz homogène, les deux côtés d'un point partagé ont le
même historique, le même débit et la même loi, donc le même `θ` ; avec le
suivi de composition, chaque côté garde le sien. Le raccourci isotherme du
gaz parfait `ρ = p/χ` est réservé au stockage isotherme. Le contrôle de
Courant inverse et la maille par défaut emploient la célérité la plus
rapide possible, `c_s(p, T_réf)` lue dans l'EOS ou la table ; le contrôle
subsonique `|u| < c` garde la plus lente, `c_T`.

**Correction développée par étage.** Avec une table liée, la forme exacte
demande deux états de l'EOS par port à chaque évaluation de Newton. Or, sur
un étage et pour un port, la correction
`C(p) = ρ(p, T_réf + θ(p)) − ρ(p, T_réf)` ne dépend que de `p`. Elle est
remplacée, une fois par point de conduite et par étage, par son
développement d'ordre deux autour de `p⁰` :

```text
C(p) ≈ C(p⁰) + C′(p⁰) (p − p⁰) + ½ C″ (p − p⁰)²
C″ = [C′(p⁰ + h) − C′(p⁰)] / h        h = p⁰ ε^(1/3)
```

La valeur et la pente en `p⁰` sont celles de la forme exacte ; la courbure
est la différence avant des pentes exactes. Newton lit la valeur, la pente
et la courbure du même polynôme. La construction coûte trois ou quatre états
de l'EOS (deux en `p⁰`, un seul si `θ(p⁰) = 0`, deux en `p⁰ + h`). Si `θ(p)`
est identiquement nul, elle n'en coûte aucun et la correction est nulle.
En `p = p⁰`, la masse volumique est au bit près celle de la forme exacte ;
un régime permanent reste donc permanent. Au-delà de
`|p − p⁰| > 3·10⁻³ p⁰` ([`EXPANSION_RADIUS`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)),
la forme exacte reprend. Le reste d'ordre trois vaut environ
`0,3 (Δp/p⁰)³` de la masse volumique au méthane GERG, de 20 à 100 bar, pour
`θ⁰` de 0 à 30 K et `τ` infini ou égal à la durée de l'étage. Il vaut
3,2·10⁻¹⁰ à 0,1 %, 8,5·10⁻⁹ à 0,3 %, 3,2·10⁻⁷ à 1 % et 4,1·10⁻⁵ à 5 %.
Le rayon place cet écart sous la tolérance relative de Newton (10⁻⁸). À
`θ⁰ = 0` et `τ = ∞`, c'est 2,7 fois le reste d'ordre trois que commet déjà
`θ(p)` quadratique le long de l'isentrope (1,2·10⁻¹⁰ à 0,1 %, 3,2·10⁻⁹ à
0,3 %). Sans table, la forme exacte ne demande qu'un état par
évaluation, autant que la masse volumique isotherme elle-même : le
développement n'apporterait rien et n'est pas employé. La forme exacte reste
accessible pour comparaison par `TransientConfig::exact_relaxed_storage`,
réglage interne absent de l'API d'étude.

**Lignes thermiques de la table.** Le développement en pression demande
encore six états de l'EOS par point et par étage (deux pour la réponse,
quatre pour le développement). Avec une table isotherme liée à une source,
des lignes thermiques sont donc calculées aux nœuds de pression de celle-ci,
aux températures `T_j = T_réf + j Δ`, `Δ = 1 K`, `|j| ≤ 6`. Chaque ligne
donne `D_j = ρ(p, T_j) − ρ(p, T_réf)` (nul sur la ligne de référence),
`ρ_T = (∂ρ/∂T)_p`, `ρ_TT = (∂²ρ/∂T²)_p`, `κ_s` et `∂κ_s/∂T` à `T_j`, avec
leurs pentes en pression. Les dérivées en température et en pression sont
des différences centrées des dérivées analytiques de l'EOS, au pas
`x ε^(1/3)`, soit neuf états par nœud sur la ligne de référence et douze sur
les autres. Une ligne est calculée à sa première lecture, une fois par
table : une journée lente n'en lit qu'une. Chaque grandeur est interpolée en
pression par un polynôme cubique d'Hermite. Tant que `|θ| ≤ 6 K`
([`TABULATED_OFFSET_LIMIT_K`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)),
la réponse de l'étage et la correction de stockage s'en déduisent sans EOS.
À moins de 0,2 K de la ligne `j` la plus proche
([`NEAR_LINE_K`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)),
avec `δ = θ − j Δ`, au coût d'une seule ligne :

```text
κ = κ_j(p⁰) + κ_T δ⁰        κ′ = κ_p + κ_pT δ⁰ + κ κ_T
ρ = ρ_table + D_j + ρ_T δ⁰ + ½ ρ_TT δ⁰²,  (∂ρ/∂T)_p = ρ_T + ρ_TT δ⁰   (temps d'échange)
C(p) = D_j(p) + ρ_T(p) δ(p) + ½ ρ_TT(p) δ(p)²
```

Plus loin, entre les deux lignes `k` et `k + 1` qui encadrent `θ`, chaque
paire (grandeur, dérivée en température) est interpolée en température par
un polynôme cubique d'Hermite, continu avec sa dérivée d'une ligne à
l'autre : `(D, ρ_T)` pour la correction, la masse volumique et `(∂ρ/∂T)_p`
du temps d'échange, `(κ, κ_T)` et `(κ_p, κ_pT)` pour la réponse. La pente
et la courbure de `C` sont les dérivées totales en `p` de la même
expression. La viscosité vient de la corrélation préparée de la table, si
bien que le temps d'échange ne demande pas non plus d'état de l'EOS. Pour
`θ = 0`, la correction est strictement nulle. Au-delà de 6 K, la voie
précédente reprend : réponse de l'EOS puis développement en pression.

Au méthane GERG de 20 à 100 bar, entre les nœuds de pression, l'écart de `C`
à la forme exacte, rapporté à la masse volumique, vaut 5,9·10⁻¹³ à 0,01 K,
6,0·10⁻¹⁰ à 0,1 K et 4,8·10⁻⁹ à 0,2 K (reste d'ordre trois du développement
près d'une ligne, environ `6·10⁻⁷ (δ/1 K)³`), puis au plus 5,5·10⁻¹⁰ entre
les lignes, de 0,21 à 6 K (5,0·10⁻⁹ à 1,2 K, de nouveau près d'une ligne).
Il reste partout sous la tolérance relative de Newton (10⁻⁸), sans
condition sur l'écart de pression de l'étage. La montée de `θ` sur 1 bar
s'écarte de celle de la réponse de l'EOS de moins de 4,1·10⁻⁶ près d'une
ligne et de 1,8·10⁻⁷ entre les lignes (écart propre à la différence avant
de `κ′` de la réponse de l'EOS). Les versions précédentes s'arrêtaient à
`|θ| ≤ 0,2 K` ; un coup de bélier de plusieurs kelvins retombait sur la
forme exacte.

La réponse de l'étage (`κ`, `κ′`, `τ`) et le développement sont calculés une
seule fois par point partagé : pour un gaz homogène, la sortie d'une maille
et l'entrée de la suivante ont la même pression, le même écart, le même
débit et la même conduite.
[Relaxation](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)
· [Assemblage](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)

**Temps d'échange gaz-paroi.** La paroi et le sol sont tenus à `T_réf`,
hypothèse déjà contenue dans le modèle isotherme. Pour une conduite de
diamètre intérieur `D` et de section `A`,

```text
1/τ = 4 h / (ρ c_p D)        h = max(h_forcé, h_libre, h_conduction)
1/τ_forcé = g(ṁ) Pr^(−2/3) / (2 A ρ D)          (Re > 2 000)
1/τ_libre = 4 Nu_libre μ / (Pr ρ D²)     Nu_libre = 0,13 Ra_D^(1/3)
Ra_D = g₀ β |θ⁰| D³ Pr / ν²       β = −(∂ρ/∂T)_p / ρ      ν = μ/ρ
1/τ_conduction = 4 × 5,783 μ / (Pr ρ D²)
```

- Convection forcée : analogie de Chilton et Colburn avec le frottement du
  noyau, `St = (λ/8) Pr^(−2/3)` ; `g(ṁ) = λ|ṁ|/η²` est le poids de Darcy
  effectif de la [loi de frottement](../../../back/crates/gazflow-core/src/elements/friction.rs),
  efficacité comprise. En laminaire (`Re ≤ 2 000`), l'analogie ne vaut pas et
  le terme est omis : la conduction et la convection libre prennent le relais.
  Une conduite déclarée sans frottement n'a pas de convection forcée.
  (A. P. Colburn, *Trans. AIChE* 29, 1933 ; T. H. Chilton et A. P. Colburn,
  *Ind. Eng. Chem.* 26, 1934)
- Convection libre turbulente du gaz au repos : corrélation de McAdams
  `Nu = 0,13 Ra^(1/3)` (*Heat Transmission*, 3ᵉ éd., 1954), avec l'écart
  `|θ⁰|` de l'état accepté.
- Plancher de conduction pure dans un cylindre à paroi isotherme :
  `Nu = j₀,₁² ≈ 2,405² = 5,783`, mode de décroissance le plus lent.
- Conductivité `k = μ c_p / Pr` avec `Pr = 0,8` constant
  ([`GAS_PRANDTL`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)) ;
  pour le méthane à 288 K, `Pr` va de 0,72 à 1 bar à 0,87 à 70 bar.

Pour le méthane GERG à 70 bar en DN500 : `τ ≈ 44 s` à 20 kg/s
(`h ≈ 425 W/(m²·K)`), `τ ≈ 6 min` au repos avec `θ = 1 K`, `τ ≈ 10 h` en
conduction seule. La longueur de relaxation `u τ = 2D Pr^(2/3)/λ`, de l'ordre
de 170 diamètres (90 m ici), est petite devant les mailles : c'est ce qui
autorise à négliger l'advection de `θ`. `TransientConfig::exchange_time_factor`
multiplie `τ` pour les essais de sensibilité (1 par défaut) ; il est sans
effet en thermique couplée.

### Thermique couplée

Avec `model_options.thermal`, la température du gaz est portée par les lots
du transport ([couplage thermique](05b-transient-thermal-coupling.md)), qui
ajoute à chaque pas accepté le travail de pression et l'échange avec le sol
ou la paroi. L'étage hydraulique suit alors la même relaxation, mais avec la
loi d'échange de ce transport, pas avec les corrélations de film :

```text
θ(p) = E θ⁰ + (1 − E)(T_paroi − T_lots) + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
ρ_stock = ρ(p, T_lots + θ(p))
τ_U = ρ c_p D / (4 U)      U global vers T_sol (U = 0 : τ = ∞, E = G = 1)
τ_f = ρ c_p D / (4 h_f)    modèle radial, vers la paroi de la maille
```

- `T_lots` est la température de la maille lue dans les lots de l'étage,
  déplacés par les débits de l'étage **sans** travail de pression ni échange
  (`TransportState::advance_thermal_advection`) et inversés à la pression de
  l'état accepté ; elle remplace `T_réf`. L'écart `θ` est rapporté à ce gaz :
  nul au départ de chaque pas accepté, puisque le transport a déjà rangé
  dans les lots le travail et l'échange du pas ; à l'étage BDF de TR-BDF2,
  c'est l'écart de l'étage intermédiaire.
- `U` est le coefficient global de la conduite (`pipe_heat_transfer_w_m2_k`,
  coefficient importé ou par défaut) et `T_sol` sa température de sol ; en
  modèle radial, `h_f = 1/(π D R_gaz-paroi)` reprend la résistance gaz-paroi
  du transport (film `gas_film_w_m2_k` et moitié interne de l'acier) et
  `T_paroi` est la température de paroi de la maille à l'état accepté, figée
  sur le pas. `ρ`, `c_p`, `κ`, `κ′` sont évalués à `(p⁰, T_lots + θ⁰)`.
- Le transport compte seul l'énergie : le travail `∫V dp` du pas, les
  échanges et le résidu `u + gz` restent ceux de
  [05b](05b-transient-thermal-coupling.md#travail-de-pression-et-bilan-du-pas).
  Le stockage relaxé est une fermeture de masse volumique ; comme les lots
  de l'étage ne reçoivent plus de travail prédit, le travail n'est pas
  compté deux fois.

L'étage et le transport décrivent ainsi le même échange (pour `U` global,
la même exponentielle, `ExponentialProfile`, avec le travail comme source
uniforme ; en radial, le transport découpe travail et échange et fait
évoluer la paroi). L'écart entre la masse volumique mémorisée en fin de pas
et celle des lots au départ du pas suivant, `ρ_mém/ρ(pⁿ, T_lots) − 1`, ne
dépasse plus l'erreur de troncature. Vidange d'une conduite fermée de 100 m,
DN600, gaz parfait à 30 bar, 2 kg/s pendant 60 s, `U = 10 W/(m²·K)`,
refroidissement de 18,7 K, TR-BDF2 :

| Pas | Relaxation couplée | Isotherme (ancien repli) |
|---|---|---|
| 12 s | 4,9·10⁻⁵ | 6,4·10⁻³ |
| 6 s | 1,4·10⁻⁵ | 3,2·10⁻³ |
| 3 s | 6,2·10⁻⁶ | 1,6·10⁻³ |

L'écart restant vient du gaz uniforme de la maille face aux deux côtés, qui
ont chacun leur variation de pression, et de `κ`, `τ` figés sur l'étage.

Une demande explicite `pipe_storage: isothermal` avec `thermal` garde le
comportement antérieur : stockage `ρ(p, T_pred)` avec les lots prédits à
l'instant de l'étage, travail de pression compris aux taux du dernier pas
accepté. `isentropic` reste refusé avec `thermal`.

**Essais.** [Couplage thermique](../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs)
· [Remplissages exacts](../../../back/crates/gazflow-core/tests/transient_filling_exact.rs)
· [Fermeture brusque](../../../back/crates/gazflow-core/tests/transient_isentropic_storage.rs)

- Remplissage adiabatique de 1 km, DN1000, gaz parfait à 30 bar, gaz à
  340 K dans un gaz à 300 K, `U = 0`, solution exacte 43,45 bar, couplage
  prédit : 1 721, 445, 110 et 25 Pa d'erreur à 120, 60, 30 et 15 s, ordre
  deux (contre 7 899, 1 976, 496 et 125 Pa en isotherme). Couplage en
  retard : 7 997 à 700 Pa, ordre un (10 546 Pa à 15 s en isotherme).
- Refroidissement d'une conduite fermée à volume constant (`U = 10`,
  solution exacte 283,045 K) : 5,7·10⁻³, 1,5·10⁻³, 3,7·10⁻⁴ et 9,3·10⁻⁵ K,
  ordre deux, identiques en couplage prédit ou en retard (contre 0,051 à
  0,00073 K en isotherme prédit, 0,640 à 0,068 K en retard, ordre un).
  Le bilan d'énergie (`u + gz`, enthalpie, travail contre `∫V dp`) ferme à
  `1e-10` de l'échelle à chaque pas.
- Limite isotherme : vidange ci-dessus avec `U = 10⁵ W/(m²·K)` et le sol à
  la température du gaz ; la pression finale diffère de 0,5 Pa de celle du
  stockage isotherme, contre 155 kPa avec `U = 0`.
- Fermeture brusque GERG ci-dessus avec thermique couplée et `U = 0` :
  saut de 43 517 Pa contre `ρ c_s Δv = 43 503 Pa` (+0,03 %) et 43 528 Pa
  en stockage isentropique ; retour en 9,47 s (`2L/c_s` = 9,37 s).
- Reprise : trois pas TR-BDF2 repris depuis l'état sérialisé redonnent le
  calcul continu au bit près ; chaque état accepté porte des écarts nuls.

**Essais.** [Relaxation thermique](../../../back/crates/gazflow-core/tests/transient_thermal_relaxation.rs)

- Limites. Pour `τ = ∞` et un gaz parfait comprimé de 50 à 60 bar en 5, 10
  et 20 pas, l'écart à `T ∝ p^(R/c_p)` vaut 1,06·10⁻³, 2,61·10⁻⁴ et
  6,50·10⁻⁵ K pour `θ = 12,19 K` : ordre 2,01. Sur la fermeture GERG
  ci-dessous, `τ = ∞` reproduit l'isentrope d'origine fixe à 3,4·10⁻⁸ près.
  Pour `τ = 0`, pressions et masses volumiques sont celles du stockage
  isotherme au bit près ; pour `τ × 10⁻¹²`, à 2·10⁻⁹ près.
- Fermeture brusque sur une conduite de 2 km, DN500, méthane GERG à 70 bar
  et 288,15 K, 20 kg/s fermés d'un coup à l'aval, 40 mailles, pas de Courant 2
  à `c_T` (2,5 à `c_s`) ; saut à la paroi lu à 0,4 traversée isotherme,
  `ρ c_s Δv = 43 503 Pa` :

| Stockage | Saut à la paroi (Pa) | Écart à `ρ c_s Δv` | Retour mesuré (s) |
|---|---|---|---|
| Isotherme, sans frottement | 34 553 | −20,6 % | 11,92 (`2L/c_T` = 11,79) |
| Isentrope, sans frottement | 43 528 | +0,06 % | 9,50 (`2L/c_s` = 9,37) |
| Relaxation, sans frottement | 43 465 | −0,09 % | 9,50 |
| Isotherme, Colebrook | 35 309 | −18,8 % | 12,03 |
| Relaxation `τ/3`, Colebrook | 44 142 | +1,47 % | 9,59 |
| Relaxation `τ`, Colebrook | 44 365 | +1,98 % | 9,59 |
| Relaxation `3τ`, Colebrook | 44 441 | +2,16 % | 9,59 |
| Isentrope, Colebrook | 44 479 | +2,24 % | 9,59 |

  Sans frottement, il n'y a pas de convection forcée ; la convection libre
  (`τ ≈ 450 s` pour `θ ≈ 0,5 K`) retire déjà 0,15 % au saut adiabatique.
  Avec frottement, le saut dépasse `ρ c_s Δv` par l'effet de remplissage
  (« line packing ») et la convection forcée (`τ ≈ 45 s`) retire 0,26 %.
  Le défaut cumulé de bilan reste sous 3,4·10⁻¹⁶ du stock avec une
  tolérance de continuité à l'arrondi.
- Volume fermé de 200 m, DN500, rempli à 10 kg/s pendant 20 s puis au
  repos : `θ` monte à 11,5 K et la pression dépasse de 2,97 bar sa valeur
  isotherme à masse égale. La pression retombe vers celle-ci : il reste
  12,2 % de l'écart à 5 min, 0,3 % à 30 min, 18 Pa à 2 h (pas de 10 s, puis
  de 120 s après 30 min). Une intégration
  indépendante du volume fermé (masse fixe,
  `dθ/dt = −θ / (τ (1 + κ (∂ρ/∂T)_p/(∂ρ/∂p)_T))`, Runge-Kutta 4 à 1 s) donne
  12,6 %, 0,29 % et 18,5 Pa. L'écart, 0,4 % de l'écart initial avec des pas
  de 10 s (1,2 % avec 30 s), vient de `τ(θ)` figé sur chaque étage : erreur
  d'ordre un en `Δt`, qui ne concerne que la convection libre.
- Limite lente : 40 km, DN600, 70 bar à l'amont, soutirage porté de 30 à
  60 kg/s en 3 h, pas de 300 s pendant 6 h. L'écart à l'isotherme reste sous
  76 Pa sur la pression aval (0,033 % de la chute de 2,3 bar) et sous 11 kg
  sur le stock (0,14 % des 8 t déstockées) ; `|θ|` ne dépasse pas 0,007 K.
- Reprise : un calcul repris depuis l'état sérialisé est identique au bit
  près au même calcul repris depuis l'état en mémoire, et à 5·10⁻¹⁴ près du
  calcul continu (seul diffère le réemploi des facteurs creux). Un état
  porteur d'écarts est refusé par les autres lois et à longueur fausse.
- Sensibilité, manœuvre d'une minute : 10 km, DN500, 70 bar, 20 kg/s
  ramenés linéairement à zéro en 60 s, 25 mailles, pas de 3 s. Pression à la
  paroi aval moins la pression de départ, en Pa :

| Stockage | 60 s | 120 s | 300 s | 600 s |
|---|---|---|---|---|
| Isotherme | 44 328 | −1 657 | 29 192 | 11 865 |
| Relaxation `τ/3` | 44 132 | 4 065 | 10 093 | 15 912 |
| Relaxation `τ` | 44 272 | 5 186 | 8 025 | 17 056 |
| Relaxation `3τ` | 44 438 | 5 887 | 7 141 | 17 778 |
| Isentrope | 44 561 | 6 318 | 6 629 | 18 218 |

  Après la manœuvre, la relaxation reste entre les deux limites et varie
  dans le sens de `τ`. L'incertitude des corrélations, ±30 % environ,
  représente ici moins de ±2 kPa sur une oscillation de ±45 kPa, alors que
  le choix isotherme déplace la phase de l'oscillation de plusieurs
  dizaines de kPa.
- Voie sans EOS contre forme exacte, table GERG isotherme liée (241 points
  de 1 à 250 bar). La voie lit les lignes thermiques pour `|θ| ≤ 6 K` et le
  développement en pression au-delà. Sur la fermeture brusque avec
  frottement ci-dessus (`θ ≈ 0,5 K`), les deux formes donnent le même saut
  (44 364,7 Pa). Les écarts relatifs maximaux valent 1,1·10⁻⁸ sur les
  pressions et 8,2·10⁻⁹ sur les masses volumiques, et `|Δθ|` reste sous
  8,4·10⁻⁷ K. Sur le remplissage du volume fermé (10 kg/s pendant 20 s
  depuis 50 bar, hausse de 18 %, `θ = 10,8 K`, puis 5 min au repos), les
  pas de 0,25 s (0,2 % par pas) donnent 3,6·10⁻⁹, 2,6·10⁻⁹ et 9,7·10⁻⁷ K ;
  les pas de 1 s (0,9 % par pas) 3,2·10⁻⁹, 2,5·10⁻⁹ et 7,5·10⁻⁷ K.
- Temps de calcul, table liée, compilation optimisée, moyenne de dix
  passages après un passage de chauffe sur le même poste (essai
  `storage_forms_cost_on_closure_and_filling`, ignoré par défaut) :
  fermeture brusque de référence (40 mailles, 50 pas) et remplissage du
  volume fermé (4 mailles, 80 pas de 0,25 s puis 30 de 10 s) à 10 kg/s
  (`θ` jusqu'à 10,8 K) et à 4 kg/s (`θ` jusqu'à 4,9 K). Les temps varient
  de 10 à 20 % d'une série à l'autre.

| Stockage | Fermeture (ms) | Remplissage 10 kg/s (ms) | Remplissage 4 kg/s (ms) |
|---|---|---|---|
| Isotherme | 12,7 à 15,6 | 4,9 à 5,8 | 4,3 à 5,1 |
| Relaxation, forme exacte | 139 | 77 à 82 | 67 à 71 |
| Relaxation rapide, ligne à `T_réf` seule (avant) | 30,8 | 14,1 | 13,2 |
| Relaxation rapide, lignes jusqu'à 6 K | 16,4 | 11,1 | 7,5 |

  Le remplissage à 10 kg/s dépasse 6 K : la fin de la montée reprend la
  voie de l'EOS, d'où un gain moindre. Sur la journée D14 ci-dessous,
  `|θ|` reste sous 0,01 K : seule la ligne de référence est lue, la
  trajectoire et les 2 817 états GERG sont inchangés au bit près, et la
  durée reste de 12,2 à 12,3 s contre 7,9 à 8,1 s en isotherme sur le même
  poste.

**Coût historique.** Cette série précède la [correction du réemploi des
densités et le nouveau relevé D14](newton57.md). Elle porte sur la journée
D14 de GasLib-135 (3 533 mailles, 3 674 points,
table GERG isotherme, TR-BDF2 adaptatif, 288 pas et 1 728 étages, deux
fils, un passage par variante sur le même poste) :

| Stockage | Durée (s) | États GERG | Assemblages de Newton | Réponse (s) | État accepté (s) | Assemblage (s) |
|---|---|---|---|---|---|---|
| Isotherme | 8,2 | 1 728 | 6 673 | 0,8 | 0,4 | 4,3 |
| Relaxation, forme exacte, avant | 120,8 | 158,4 M | 10 020 | 17,1 | 15,6 | 83,8 |
| Relaxation, forme exacte, points partagés | 106,8 | 146,7 M | 10 020 | 9,0 | 14,8 | 79,0 |
| Relaxation développée en pression | 36,1 | 38,1 M | 10 021 | 25,0 | 0,5 | 7,0 |
| Relaxation tabulée à `T_réf` | 13,8 | 2 817 | 10 020 | 2,1 | 0,7 | 7,6 |
| Relaxation tabulée, une factorisation par type d'étage | 12,4 | 2 817 | 8 216 | 2,2 | 0,7 | 6,4 |

La ligne « avant » précède le partage des points : la réponse de l'étage
y était calculée deux fois par point intérieur. Avec la table, il ne reste
que les 1 089 états de la ligne thermique, calculée une fois. Le calcul
tabulé dure 1,51 fois l'isotherme. Le reste vient surtout de Newton. Le
calcul porte 23 % d'assemblages de plus qu'en isotherme. Chaque assemblage
interpole aussi la ligne thermique à chaque port, et la réponse de chaque
point (frottement de Colebrook, viscosité) est recalculée à chaque étage.
Chaque série de pas entiers ou de demi-pas garde ses propres facteurs.
La tangente porte la
pente de stockage `(∂ρ/∂p)_T + (∂ρ/∂T)_p G κ`, où
`G = (1 − e^(−Δt/τ)) τ/Δt` dépend de la durée écoulée : `0,586 Δt` au
trapèze, `0,414 Δt` à l'étage BDF. Avec une seule factorisation pour toute
la journée, il fallait 10 020 assemblages. Avec `τ × 0`, on revient à 6 673
assemblages et à la trajectoire isotherme au bit près ; avec `τ × ∞`
(`G = 1`), à 6 741. Une factorisation par type d'étage ramène le compte à
8 216. Elle ramène aussi le défaut cumulé de bilan de la journée de
−1,8·10⁻⁴ kg à 1,6·10⁻⁷ kg (1,2·10⁻⁵ kg en isotherme). Ce relevé seul
ne permet pas d’isoler l’effet des variations de `τ` au cours de la journée.
[Banc D14](../validation/benchmarks/d14-full-networks/README.md)
(`GAZFLOW_D14_PIPE_STORAGE`, `GAZFLOW_D14_RELAXATION=exact`)

**Limites.**

- Capacité thermique de la paroi d'acier non représentée hors du modèle
  radial de la thermique couplée : la paroi est tenue à `T_réf` (ou à
  `T_sol` derrière le coefficient global `U`). Pour un DN500 de 10 mm d'acier à 70 bar, la paroi
  (`ρ_acier c_acier e ≈ 37 kJ/(m²·K)`) stocke environ deux fois plus de chaleur
  par m² que le gaz (`ρ c_p D/4 ≈ 19 kJ/(m²·K)`). Entre la minute (échange
  gaz-paroi) et l'heure (échange paroi-sol), le gaz réel garde donc une
  partie de son écart, de l'ordre du tiers, que le modèle efface.
- Corrélations d'échange à ±30 % environ ; `Pr` constant ; convection libre
  d'une plaque appliquée à l'intérieur d'un cylindre horizontal, connue au
  repos à un facteur deux près ; analogie de Chilton-Colburn hors laminaire
  seulement. Voir la sensibilité ci-dessus et
  [les limites](../limitations.md) pour l'effet de la convection libre sur
  une journée d'un grand réseau. En thermique couplée, les corrélations ne
  servent pas : l'échange est celui du modèle thermique de l'étude.
- Advection de `θ` négligée : la longueur de relaxation (de l'ordre de
  170 D) doit rester petite devant les mailles ; une maille très fine
  derrière un front rapide n'est plus dans ce cas.
- `τ`, `κ` et `κ′` figés sur chaque étage : ordre deux en `Δp` le long de
  l'isentrope, ordre un en `Δt` pour la dépendance de `τ` à `θ`. Avec une
  table liée, pour `|θ| ≤ 6 K`, réponse et correction sont lues sur les
  lignes thermiques (développement autour d'une ligne à moins de 0,2 K,
  interpolation d'Hermite en température entre deux lignes) ; au-delà, la
  correction est développée à l'ordre deux en pression, dans
  `|Δp| ≤ 0,3 %` de `p⁰`, puis évaluée sous sa forme exacte. Le passage
  d'une voie à l'autre (0,2 K d'une ligne, 6 K, 0,3 %) laisse un saut de
  la correction de l'ordre de son erreur, sous 10⁻⁸ de la masse volumique.
- En thermique couplée avec un coefficient global `U`, le gaz n'échange
  qu'en `τ_U = ρ c_p D/(4U)`, de l'ordre de 2,6 h pour un DN500 à 70 bar et
  `U ≈ 2 W/(m²·K)` : il garde la chaleur de compression des heures, comme le
  transport des lots, là où le film des corrélations la céderait en une
  minute à la paroi. Seul le modèle radial représente cette paroi.
- Ruptures et écoulements critiques hors du domaine.

**Isentrope d'origine fixe.** La loi `pipe_storage: isentropic` est la
limite `τ = ∞` à origine fixe : chaque point reçoit au premier pas une
origine `p_réf` (`pipe_isentropic_reference_pa_abs`) et suit l'isentrope du
gaz réel qui passe par `(p_réf, T_réf)`, intégrée en `ln p` par Runge-Kutta
d'ordre 4 (écart de 5·10⁻¹³ à la loi du gaz parfait entre 70 et 40 bar,
entropie GERG constante à 10⁻⁶ J/(kg·K) près de 20 à 120 bar). Elle ne
relaxe jamais : une variation de pression durable de `Δp` laisse un écart
de `(∂T/∂p)_s Δp`, soit 1,8 K par bar à 40 bar et 1,1 K par bar à 70 bar
pour le méthane. Elle reste une référence de vérification ; la relaxation
thermique la contient. [Stockage isentropique](../../../back/crates/gazflow-core/src/elements/pipe/isentropic.rs)
· [Essais](../../../back/crates/gazflow-core/tests/transient_isentropic_storage.rs)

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
Le résidu scalaire exige le même maillage et l’identité bit à bit des deux
pressions et des deux débits en unités SI. Il ne relit les densités que si
les deux évaluations utilisent le stockage isotherme aux deux ports.
Avec relaxation ou isentrope, il recalcule les densités avec les lois de
l’étage courant. Le réemploi du terme spatial avec convection et celui du
terme historique du trapèze exigent aussi l’identité des deux densités.
Les termes temporels, les normalisations et les dérivées sont recalculés.
Un champ local de gaz, un nouveau maillage ou une reprise C12 impose un
calcul neuf. La [mesure du réemploi](../validation/benchmarks/d14-full-networks/reemploi.md)
concerne la configuration à stations en dérivation forcée.
