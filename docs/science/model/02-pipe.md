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
