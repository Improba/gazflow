# Conduites et organes passifs isothermes

Les inconnues locales sont les pressions absolues aux deux extrémités, en Pa, et le débit massique signé `ṁ`, en kg/s. Le signe positif suit l’orientation du lien. L’assemblage stationnaire utilise une maille par conduite par défaut. Un raffinement répartit la longueur et le dénivelé entre les mailles et conserve un débit uniforme. [Plan noyau v2, §4.2, §4.3 et §5.1](../../plans/plan-noyau-v2.md)

## Quantité de mouvement dans une maille

La densité est évaluée à la pression moyenne

```text
p_m = (2/3) · [p₁ + p₂ − p₁p₂ / (p₁ + p₂)].
χ = p_m / ρ(p_m, T, composition) = Z_m R_s T.
```

La formule reste définie pour deux pressions égales et positives. Le terme gravitaire est intégré sur la pente de la maille avec `χ` constant. En notant `A = πD²/4`, le résidu en Pa² est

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

Le frottement de Darcy est évalué sous la forme `g(ṁ) = λ|ṁ|`. Jusqu’à `Re = 2000`, `g = 16πDμ` découle de Hagen-Poiseuille. Le produit `gṁ` est donc exactement linéaire et dérivable au voisinage du débit nul. Entre `Re = 2000` et 4000, le raccord quintique `6t⁵ − 15t⁴ + 10t³` mélange les valeurs laminaire et turbulente de `g`. Le poids, sa pente et sa courbure se raccordent aux deux extrémités. L’efficacité `η` divise le coefficient par `η²`. [Plan noyau v2, §4.2](../../plans/plan-noyau-v2.md#42-conduite-régime-permanent)

Dans la branche turbulente, Colebrook-White utilise cinq itérations de Newton en `1/√λ` initialisées par Hofer. Hofer peut aussi servir de fermeture explicite. Nikuradse utilise la limite pleinement rugueuse de Colebrook, qui demande une rugosité positive. La variante de recoupement pandapipes 0.12.0 ajoute à `64/Re` le terme gaz `[2 log₁₀(D/k) + 1,14]⁻²`. Le facteur de Darcy constant est disponible pour les références analytiques. [Colebrook](https://doi.org/10.1680/ijoti.1939.13150) · [Pambour et al., équations 8 et 9](https://pure.rug.nl/ws/portalfiles/portal/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=6) · [Source de pandapipes 0.12.0](https://github.com/e2nIEE/pandapipes/blob/v0.12.0/src/pandapipes/pf/derivative_toolbox.py#L75-L81)

Les tests comparent la solution au résidu implicite de Colebrook et aux deux lectures graphiques publiées par Moody. Ils vérifient séparément les dérivées aux deux raccords. [Moody, exemples 1 et 2](https://ocw.camins.upc.edu/materials_guia/250336/2020/MoodyLFpaper1944.pdf#page=4)

L’évaluation dérivable de la viscosité utilise la densité de l’EOS. En évaluation directe, Newton utilise la dérivée de densité renvoyée par l’EOS. L’évaluation d’ordre deux d’une EOS externe approxime la courbure à partir de cette dérivée, par différences centrées sur `p_m ± p_m·ε_machine^(1/3)`. Elle demande deux états supplémentaires dans le domaine. Une table configurée fournit la pente et la courbure de son interpolant avec la composition correspondante. [Modèles gaz et transport](01-gas.md)

Les diagnostics de maille donnent la densité, la viscosité, le Reynolds, le facteur de Darcy effectif, la vitesse signée et le Mach absolu. La densité, la viscosité, la vitesse et le Mach publiés pour la maille sont ceux de sa pression moyenne `p_m`. Les avertissements (vitesse au-delà du seuil déclaré, Mach au-delà de 0,2) sont évalués à l'extrémité basse pression, à `min(p₁, p₂)`, où la masse volumique est la plus faible et la vitesse la plus grande : une maille peut donc avertir alors que son Mach publié reste sous le seuil. Le facteur singulier des modèles dynamiques est absent à débit nul et lorsque sa divergence près de zéro dépasse la capacité de représentation numérique. Le produit de frottement et le résidu restent finis.

## Organes à état fixé

Une vanne ouverte et un shortPipe imposent la même pression aux deux extrémités. Une vanne fermée impose un débit nul. Leurs états sont fournis à l’assemblage.

Pour un coefficient de traînée sans dimension `ζ`, la chute locale est `ζṁ√(ṁ²+ε²)/(2ρ_amont A²)`. L’amont suit le signe du débit. Le lissage utilise `ε = 10⁻¹⁰ ṁ_ref`. À `|ṁ| ≥ 10⁻⁶ ṁ_ref`, la variation relative du module est au plus `5 × 10⁻⁹`. La perte vaut exactement zéro quand `ṁ = 0`.

La perte fixe GasLib a pour module la pression déclarée `ξ`, en Pa. Elle suit le sens de l’écoulement. Le noyau régularise le signe : le résidu est `Δp − ξ·ṁ/√(ṁ²+ε²)`, avec le même `ε = 1e-10·ṁ_ref` que la résistance en `ζ`. À débit nul, `Δp = 0` : une antenne sans demande prend la pression de la source quel que soit le sens de l’arc, et aucune pression ne dépend de l’orientation. Dès `|ṁ| ≥ 1e-6·ṁ_ref`, la perte vaut `ξ` à `5e-9` près en relatif. La dérivée en débit est non nulle près de zéro (`−ξ/ε` à l’origine) et nulle en pratique au-delà. Le rang structurel, lui, ignore cette dérivée : une perte fixe entre deux frontières de pression laisse le débit indéterminé et reste signalée comme mal posée. [Description GasLib des résistances](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10) · [Tasseff et al., équations 10a et 10b](https://doi.org/10.1016/j.compchemeng.2022.108032)

## Maille transitoire isotherme

La maille boîte conserve une pression absolue et un débit massique orienté à chacun de ses deux ports. Euler implicite impose la variation du stock trapézoïdal `A Δx (ρ₁ + ρ₂) / 2` divisée par le pas et l'égale au débit d'entrée moins le débit de sortie. Les masses volumiques du pas accepté précédent sont mémorisées. [Forme boîte et conditions de ports, Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0)

La loi de quantité de mouvement partage la fermeture au centre de la maille, le frottement et l'ajustement exponentiel avec le solveur stationnaire. Le frottement est la moyenne des deux contributions de débit calculées avec la même viscosité de maille. L'inertie retranche au résidu stationnaire `p̄ Δx_e [Δm₁ + Δm₂] / (A Δt)`. En option, on retranche aussi le gradient centré de `m²/ρ` multiplié par `2 p̄ Δx_e /(A² Δx)`. La pression moyenne de ces deux termes inertiels est arithmétique. Le maillage est commun aux deux régimes. [Équations du plan §4.3](../../plans/plan-noyau-v2.md#43-conduite-régime-transitoire-euler-isotherme)

Une maille courte quasi stationnaire conserve son volume et emploie la perte de charge algébrique. Le modèle sans frottement est une fermeture distincte pour les références acoustiques. Les essais locaux vérifient l'inertie, le stockage, l'orientation avec ou sans transport convectif et la limite stationnaire sur une conduite inclinée. [ADR du stockage](../../architecture/adr/l6-stockage-conduites-courtes.md) · [Oracles locaux](../../../back/crates/gazflow-core/tests/transient_box.rs)

La célérité isotherme de la boîte est
`c_T = [(∂ρ/∂p)_(T,x)]^(-1/2)`. La continuité et la quantité de mouvement
donnent les caractéristiques `±c_T` sans transport convectif et
`u ± c_T` avec transport convectif. Pour le pas implicite, le calcul
requiert à chaque maille une durée strictement supérieure à
`Δx / (2 min|λ|)`, où le minimum porte sur les deux vitesses
caractéristiques aux deux ports. Une maille à quantité de mouvement
algébrique suit le bilan de stockage, sans caractéristique d'onde propre.
[Kolb, Lang et Bales](https://link.springer.com/article/10.1007/s11075-009-9287-y) · [Qualification acoustique](../validation/transient/l6-synthetic.md)

## Volumes finis caractéristiques sur une conduite isolée

Le module expérimental `gazflow_core::transient::characteristic_pipe` étudie
la propagation et une fermeture amont dans une conduite horizontale de
section constante, initialement au repos à la pression absolue `p₀`.
L'aval est une paroi imperméable. L'amont impose une pression affine par
morceaux puis, si l'appelant le demande, devient une paroi imperméable.
Le module ne prend en charge ni le couplage aux nœuds du réseau, ni la
détection des événements, ni le choix du pas. Les essais ne qualifient
pas le solveur implicite TR-BDF2 ni le parcours web R03.

### Modèle et unités

Pour un gaz parfait isotherme, on pose `c² = Rₛ T`, `ρ = p/c²`,
`A = πD²/4`, `Z = c/A` et `p′ = p − p₀`. Le débit massique `q` est positif
vers l'aval. En l'absence de convection et de gravité, les équations sont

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

Le germe de Newton tient compte des nouvelles pressions fixées et de la
mise à l’échelle. Le terme historique utilise les pressions absolues en
Pa de l’état précédent, recueillies lors de la validation des points de
conduite avec les masses volumiques et les débits. L’étage BDF valide
aussi l’état antérieur sur la grille et les groupes de pression de
l’étage courant. Les termes trapézoïdaux gardent l’ordre des cellules.

Les deux tableaux d’évaluation de Newton ne sont réutilisés que pour un
assemblage entièrement constitué de cellules actives en boîte et le même
objet de disposition partagé. À dimension égale, une reconstruction
invalide les tableaux. Les sauvegardes de branche C12 ne les recopient
pas. Les [tests de réutilisation](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
confrontent les résidus, les dérivées et le bilan aux calculs avec
tableaux neufs. Voir aussi la [seconde campagne D14](../validation/benchmarks/d14-full-networks/README.md).
