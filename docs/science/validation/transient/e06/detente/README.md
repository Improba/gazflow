# R21 · Premier trajet d’une détente en gaz parfait

**Le témoin idéal atteint Mach 1 à la sortie dès l’ouverture.** La condition
subsonique du moteur de réseau est donc dépassée à cette frontière. Dans
l’essai 11 du SINTEF, les délais de cinq niveaux de baisse de pression
entre PT201 et PT205 sont plus courts de 65 à 143 µs que ceux du témoin.
La sensibilité aux mesures empêche de conclure sur l’origine de ces écarts.
La comparaison concerne le [calcul analytique autonome](detente.py).
Le [refus E06](../README.md) et les limites de GazFlow restent en vigueur.

La [sensibilité aux lois de gaz réel](gaz_reel.md) reprend les mêmes passages
avec Peng-Robinson et HEOS. Elle reste extérieure au solveur de réseau.

## Observations recevables

Le [classeur original](https://zenodo.org/records/3928227) provient de
S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang et
S. W. Løvseth, SINTEF Energy Research, 2020, DOI 10.5281/zenodo.3928227,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Le [lecteur](essai11.py)
réutilise l’[audit du classeur](../azote/README.md) pour vérifier les empreintes,
les colonnes et les unités. Les résultats dérivés reproduisent les intervalles
des premiers passages et les transformations ci-dessous.

Le [protocole](protocole.md) a été écrit avant l’extraction des passages,
après consultation des extrema. Les cinq voies de pression partagent
l’horloge `tPT`. Les distances à l’ouverture à 10 °C sont 0,080, 0,180,
0,280, 0,484 et 0,799 m. Le fichier fournit 7 183 échantillons par voie
de −51,830 à +19,991 ms, espacés de 8 à 11 µs. Les auteurs décrivent la
mesure de vitesse à partir des cinq premiers capteurs à forte pression
et l’influence des incertitudes de position, de temps, de filtrage et de
pression. [Munkejord et al., Energy 211, §2.4.3 et §4.2](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=10)

Pour chaque voie, la baisse est calculée depuis sa médiane entre −45 et
−5 ms. On interpole linéairement le premier passage entre deux échantillons.
Les 25 passages apparaissent dans l’ordre des positions et aucun retour
au-dessus des pressions correspondantes n’apparaît jusqu’à la fin de la
fenêtre. La vitesse observée est l’inverse de la pente de la régression
`t = b + ax` sur les cinq positions. Le délai utilise seulement les deux
extrémités. Un décalage temporel commun se retranche, comme un décalage
constant de pression propre à chaque appareil. Aucune courbe n’est réalignée
sur un instant supposé de rupture.

| Baisse locale (bar) | Délai observé (µs) | Délai idéal (µs) | Vitesse observée (m/s) | Vitesse idéale (m/s) | Sensibilité de la vitesse observée (m/s) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 2 105,2 | 2 169,9 | 340,76 | 331,35 | 325,08 à 357,25 |
| 5 | 2 227,8 | 2 296,5 | 322,09 | 313,08 | 308,07 à 336,51 |
| 10 | 2 477,3 | 2 565,7 | 289,47 | 280,24 | 274,69 à 305,30 |
| 15 | 2 835,9 | 2 949,2 | 252,89 | 243,79 | 238,41 à 269,25 |
| 20 | 3 402,8 | 3 546,1 | 211,40 | 202,76 | 195,88 à 229,37 |

Le [détail par capteur](confrontation.json) contient les dates encadrantes,
les baisses, les résidus maximaux de régression et les deux hypothèses de
pression initiale. À 5,13 MPa absolus, le témoin sous-estime la vitesse de
propagation des niveaux de 8,64 à 9,41 m/s. Avec 5,23 MPa absolus,
hypothèse alternative de sensibilité à une référence de pression décalée de
1 bar, le sens de l’écart persiste. Ces vitesses décrivent des niveaux de
pression, distincts des particules de gaz et de la tête de l’onde.

Les auteurs donnent une incertitude élargie de 60 kPa sur une pression.
On perturbe ici la différence de pression de ±120 kPa en additionnant les
deux amplitudes. Par voie, on prend les dates brutes extérieures encadrant
les passages aux deux niveaux perturbés. Chaque date contribue à la pente
avec le coefficient `(xᵢ−x̄)/Σ(xⱼ−x̄)²`. Son signe détermine l’extrémité à
utiliser pour chaque borne. Toutes les vitesses idéales entrent dans les
plages obtenues. **Ces plages n’ont aucun niveau de confiance associé.**
La corrélation des erreurs, les positions réelles, les retards de réponse
et le filtrage ne sont pas caractérisés ici. L’exemple d’incertitude de
vitesse du tableau 5 des auteurs porte sur l’essai 8.
[Analyse métrologique, §2.4](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=9)

## Solution par similitude

On suppose un tube de section constante `A`, un gaz parfait initialement
uniforme et immobile, une ouverture totale instantanée à `x=0` et un
fond fermé à `x=L`. La coordonnée x croît vers le fond. La vitesse u est
positive vers la sortie. L’écoulement d’Euler est unidimensionnel et
isentropique, sans frottement ni transfert thermique. On s’arrête à
`t=L/c₀`, au premier contact de l’onde avec le fond. Le jet extérieur
et le processus d’ouverture du disque sont exclus.

Dans la détente centrée, l’invariant `u + kc = kc₀` et la caractéristique
`x/t = c−u` déterminent l’état. Avec `k = 2/(γ−1)`, `c₀² = γRT₀` et
`ρ₀ = p₀/(RT₀)`, il vient

```text
y = c/c₀ = (k + x/(c₀t))/(k+1)
u = kc₀(1−y)
p = p₀ y^(k+2)       ρ = ρ₀ y^k       T = T₀ y²
```

Cette pression est celle de [Cleaver et Cumber, équation 5](https://www.icheme.org/media/10230/xv-paper-15.pdf#page=3).
La [construction par invariants, Stanford AA214, p. 36](https://web.stanford.edu/group/frg/course_work/AA214/CA-AA214-Ch5.pdf#page=37)
utilise le sens spatial opposé. En amont de la tête, `x ≥ c₀t`, le gaz est
au repos. Le calcul est borné à `1,1 ≤ γ ≤ 5/3` et `0 < p_ext < p₀`.

À la sortie, le rayon `x/t=0` donne `u=c` et la pression critique
`p* = p₀ [k/(k+1)]^(k+2)`. C’est le rapport de l’onde instationnaire
issue du repos. Si `p_ext ≤ p*`, la pression intérieure de sortie vaut
`p*`. Sinon, elle vaut `p_ext` et un plateau subsonique de cet état
s’étend jusqu’à `x = (c_e−u_e)t`. Ce modèle de frontière reste une
hypothèse imposée au témoin.

Pour un niveau `p` entre la pression de sortie et la pression initiale,
la vitesse de propagation est `w = c₀ [(k+1)(p/p₀)^(1/(k+2)) − k]`.
Le premier instant de pression inférieure ou égale est `x/w` lorsque
`w>0` et que ce temps appartient au premier trajet. Le code rend `None`
si le niveau n’est pas atteint pendant ce trajet. À la sortie, un seuil
franchi par le saut initial est daté `0⁺`. La valeur à `t=0` est celle
du repos. Un niveau égal à `p₀` est déjà atteint partout à l’origine.

## Bilans du témoin idéal

La longueur et le diamètre utilisés valent 61,654 m et 40,8 mm.
Les 283,15 K et 5,13 MPa reprennent les conditions nominales de
l’[essai 11, tableau 6](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12),
avec l’hypothèse explicite de pression absolue. La contre-pression fixée
à 0,1 MPa, le repos initial et `γ=1,4` constant sont des hypothèses.
La [masse molaire NIST](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7727379&Mask=1)
de 28,0134 g/mol et la [constante molaire CODATA](https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf#page=50)
donnent `R = 296,803052 J/(kg K)`.

Le programme intègre séparément dans l’espace la masse, la quantité de
mouvement orientée vers la sortie et l’énergie interne plus cinétique.
Dans la zone de détente, `dx = c₀t(k+1) dy`. Les primitives de `y^k` et
`y^(k+2)` donnent masse et énergie interne. Pour les deux moments de
vitesse, le calcul intègre `s^m (1−s)^k` avec `s=1−y` et `m=1,2` par
développement binomial jusqu’au terme 48 pour éviter des soustractions
de valeurs proches. Dans la plage retenue, `0 ≤ s ≤ 1/4` et `3 ≤ k ≤ 20`.
Les régions uniformes s’ajoutent par leur longueur. Les variations
sont confrontées aux flux de frontière, constants pendant le premier
trajet, en incluant le travail de pression et l’effort au fond.

```text
q = Aρ_e u_e
ΔM = −t q
ΔP = t [A(p₀−p_e) − q u_e]
ΔE = −t q [γRT_e/(γ−1) + u_e²/2]
```

La [référence numérique](reference.json) donne une célérité initiale de
343,010 m/s, une pression critique de 1,43169 MPa et un premier trajet de
179,744 ms. Sur cet intervalle, 1,64785 kg et 403,913 kJ sortent du
volume idéal. Les mesures sélectionnées ne permettent de contrôler ni ces
flux, ni l’état sonique au débouché, ni les bilans. La circulation initiale
éventuelle, l’ouverture réelle du disque, les propriétés réelles de l’azote,
les échanges pariétaux et l’évolution après réflexion restent hors de
cette comparaison. Aucune conclusion de sûreté ni extension aux accidents,
aux chocs ou aux changements de phase ne peut en être déduite.

## Reproduction

Python 3.10+ standard. Depuis la racine du dépôt, définir `AZOTE_XLSX`
avec le chemin du [classeur original](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1).
Le fichier reste hors dépôt. Les huit contrôles sans classeur sont autonomes.
Le neuvième rejoue les relevés. Un échec de vérification du classeur ou
du protocole donne le code 2.

```sh
D=docs/science/validation/transient/e06/detente
python3 -B "$D/detente.py" > reference-rejouee.json
cmp "$D/reference.json" reference-rejouee.json
nice -n 18 python3 -B "$D/essai11.py" "$AZOTE_XLSX" > confrontation-rejouee.json
cmp "$D/confrontation.json" confrontation-rejouee.json
AZOTE_XLSX="$AZOTE_XLSX" nice -n 18 python3 -B -m unittest discover -v -s "$D" -p test_detente.py
```

Les [tests](test_detente.py) vérifient les deux régimes de sortie, les
refus et le passage à l’horizon, le cas rationnel `γ=7/5`, les bilans
relatifs à 10⁻¹² et les intégrales spatiales par quadrature indépendante
de Simpson à 2 × 10⁻¹⁰ en relatif. Une seconde quadrature en pression
reprend `w = c − ∫ₚᵖ⁰ dp/(ρc)` de Munkejord et al., équation 3.
Les 32 combinaisons extrêmes de cinq dates synthétiques vérifient les
bornes de la régression. Ces tolérances concernent les calculs internes.
