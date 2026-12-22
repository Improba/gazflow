# Banc de rupture · domaine et méthode

[Retour aux résultats](README.md) · [Plan initial](protocole.md) ·
[Restriction de la table](complement.md) · [Témoin raccourci](temoin.md)

## Conditions imposées

Le gaz pur et le métal sont initialement au repos et à 283,15 K. Le gaz
est à 5,13 MPa absolus. La rupture instantanée crée deux sorties de pleine
section face à une contre-pression de 0,10 MPa. Les jets libres ne se
rencontrent pas dans le modèle. Chaque côté a un tronc de diamètre
intérieur 40,8 mm et des piquages perpendiculaires de même diamètre.
Tous les fonds sont fermés. L'abscisse de chaque tronc part de sa lèvre.
L'axe des bras parallèles part du té vers le fond. Les deux côtés
n'échangent plus rien. Le solveur les avance séparément et restitue
les mêmes 121 dates, même lorsque les pas internes sont différents.
Le premier échantillon donne le débit et la pression soniques à 0⁺ et
des stocks encore intacts.

## Équations et propriétés

Le [solveur](reseau.cpp) reprend sans modification les lois générales
de [paroi_reelle](../detente/paroi_reelle/README.md) et les deux
[demi-pas de source](../detente/thermique40/README.md) de tube49.
En notant ρ la masse volumique, u la vitesse axiale, e l'énergie
interne massique et E = ρ(e + u²/2), le vecteur conservé et son flux sont

```text
U = (ρ, ρu, E)
F = (ρu, ρu² + p, u(E + p))
∂U/∂t + ∂F/∂x = (0, −fρu|u|/(2D), 4q/D)
```

Le flux surfacique q est positif quand le gaz reçoit de l'énergie.
Le freinage garde l'énergie totale dans le gaz. La loi de Haaland
emploie la rugosité supposée de 0,25 µm avec raccord au régime
laminaire. En mode acier, la convection de Colburn reste désactivée
à Re ≤ 10 000. Au-delà, la température de récupération inclut
0,89 u²/(2 cp). La paroi de 3,75 mm est isolée à l'extérieur.
La conduction radiale est résolue dans des couronnes de même épaisseur.
L'échange de chaque demi-pas retire au métal ce qu'il apporte au gaz.
Les conditions de régime établi près des tés et de la rupture restent
incertaines. La loi ne résout ni couche limite transitoire, ni
convection naturelle, ni transfert axial de chaleur dans la paroi.

[CoolProp HEOS pour le méthane](https://coolprop.org/fluid_properties/fluids/Methane.html)
emploie la loi de Setzmann et Wagner. Les [tables](tables.py)
donnent p(ρ,e) en Hermite bicubique et T, μ, cp et Pr par interpolation
bilinéaire. La célérité utilise les dérivées du même polynôme que la
pression, c² = ∂p/∂ρ à e fixé + p/ρ² fois ∂p/∂e à ρ fixé. Chaque gaz
a 64 × 128 rectangles. L'azote garde le domaine de tube49,
2 à 70 kg/m³ et 110 à 245 kJ/kg. Le méthane reste entre 2 et
42 kg/m³ et 535 et 740 kJ/kg, dans la convention d'énergie de
CoolProp 8.1.0. Les sommets et les 8 192 centres par gaz doivent être
gazeux ou supercritiques. Sous la température critique, pour le méthane,
ρ doit rester inférieur à 90 % de la masse volumique de vapeur saturée
à cette température. C'est un contrôle échantillonné de la table.
Il ne constitue ni une preuve continue ni une détection de condensation
dans le réseau réel ou dans le jet.

La sortie reprend l'isentrope locale de la maille voisine par intégration
de d(ρ,u,e)/d ln ρ = (ρ,c,p/ρ) jusqu'à u + c = 0. Le contrôle
indépendant part du repos et cherche par dichotomie la pression telle
que l'intégrale de 1/(ρ c) entre cette pression et la pression initiale,
à entropie constante, égale la célérité finale. Cette quadrature de
Gauss-Legendre à 32 points interroge CoolProp directement. Elle contrôle
la discrétisation et l'interpolation, avec la même loi physique.

## Flux et jonctions

Chaque conduite a des cellules uniformes. Reconstruction minmod de
(ρ,u,e), pentes nulles aux extrémités, flux de Rusanov, image miroir
aux fonds et deux étages de Heun. Chaque té est traité aux deux étages
avec les primitives interpolées entre les deux centres encadrant le
piquage. On construit l'état latéral du tronc (ρ, 0, e), vitesse normale
nulle avant le calcul du flux. Comme dans
[branches50](../branches50/methode.md), le flux entre cet état et la
première maille du bras utilise les ondes locales de Rusanov.

Pour un flux latéral Fᵦ orienté vers le bras, la variation intégrée du
bras contient +A Fᵦ. Les deux mailles du tronc reçoivent ensemble
−A (Fᵦ₁, 0, Fᵦ₃), réparti selon les poids d'interpolation. La composante
A Fᵦ₂ est la réaction transversale du té sur le gaz. Elle comprend la
poussée statique et subsiste même au repos. On n'additionne pas les
impulsions du tronc et des bras comme des scalaires de même axe.
Le modèle impose une projection de vitesse et ignore les pertes de
raccord, les tourbillons et les contraintes structurelles. Il n'impose
pas une pression commune à trois traces de Riemann. La réduction des
écarts de grille ne démontre pas la justesse physique de cette fermeture.

À chaque pas, le critère de Courant utilise le plus grand |u|+c des
faces, y compris les sorties. Le majorant est multiplié par 1,5 pour
un tronc avec piquages, soit trois faces possibles par maille. Les
supports de deux tés doivent être disjoints. Le pas est arrondi vers
le bas pour atteindre toutes les dates d'échantillonnage. Refus au
premier état hors table, à une maille intérieure non subsonique évaluée
par l'intégrateur, une sortie sonique incompatible avec l'atmosphère,
un CFL supérieur à 0,45 ou une instabilité du pas radial.

Les bilans utilisent les flux intégrés des deux étages de Heun et les
sources des deux demi-pas. Dans chaque tronçon, la variation du stock
doit égaler l'entrée moins le fond moins les prélèvements latéraux plus
la source de paroi. On contrôle en plus, par côté, les échanges aux tés,
les stocks de gaz avec métal, les impulsions sur les deux axes et les
réactions des raccords. Échelles de résidu définies dans le
[plan](protocole.md). Les tests injectent notamment deux erreurs qui
s'annulent au niveau global.

## Interface expérimentale

[Scénario complet](methane.json). Le format JSON rejette les clés inconnues
ou répétées et limite le fichier à 16 Kio. Les pressions, température,
diamètre, rugosité et nature de l'acier sont fixes.

| Champ | Sens et limites |
|---|---|
| `gas` | `Methane` ou `Nitrogen` pur |
| `wall` | `free` sans source, `adiabatic` avec frottement, `steel` avec frottement et acier |
| `layers` | 8, 16 ou 32 pour l'acier, 0 sinon |
| `cells_per_l` | N parmi 128, 256, 512, 1 024, pour L = 61,654 m |
| `duration_s` | 0,01 à 0,35 s, sous réserve de validité sur tous les pas |
| `left`, `right` | Deux côtés indépendants, chacun avec les trois champs ci-dessous |
| `length_m` | Longueur du tronc entre L/4 et 2L. Longueur cumulée par côté au plus 4L |
| `branches` | 0 à 20 objets de `position_m` croissante sur le tronc, écart d'au moins 3L/N entre voisins et aux bords, `length_m` de 2 m à L |
| `sensors_m` | 0 à 16 positions croissantes sur le tronc, extrémités admises |

Le nombre de cellules par tronçon est l'entier le plus proche de N fois
sa longueur divisée par L. Les longueurs physiques restent exactes.
Les capteurs interpolent les pressions entre centres et prolongent la
maille extrême jusqu'au bord. Un capteur en zéro et `lip_pa` donnent
donc deux valeurs distinctes. Sur les grilles 128 et 256, PT201 est
dans la première demi-maille. À 512 cellules il est entre centres.

Le rapport JSON reprend le scénario et les contrôles de propriétés.
Chaque côté donne `frames` (pression absolue en Pa, débit sortant en
kg/s, masse cumulée en kg), `pipes` (tronc puis bras dans l'ordre
déclaré), le minimum des pressions de sortie aux étages internes et
les contrôles de stabilité et de conservation. Dans chaque tronçon,
`initial`, `stock`, `inlet`, `end`, `lateral` et `wall` sont des triplets
intégrés en kg, N·s et J. `inlet` est orienté dans la conduite. À la
lèvre, sa masse est négative. Au té, celle du bras est négative s'il
alimente le tronc. Les énergies des deux gaz n'ont pas la même origine.
La variation de température du métal est donnée en K pour la première
couronne, aux extrêmes de toutes les cellules et de tous les pas.
Un échec interrompt le calcul avant émission du JSON.
