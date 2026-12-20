# R21 · Le frottement améliore-t-il aussi les petites baisses en gaz réel ?

**Oui pour HEOS dans cet essai. Pour Peng-Robinson, l’erreur augmente
encore à 2 bar.** À 5,13 MPa, le frottement réduit l’erreur absolue
moyenne (EAM) sur les 42 délais mesurés de 2,339 à 0,994 ms en HEOS et de
2,163 à 0,861 ms en Peng-Robinson (PR). La plus petite moyenne globale
ne garantit donc pas une amélioration à chaque niveau.

**Une baisse de 15 bar prévue à PT213 manque toujours dans les mesures.**
Avec frottement à 5,13 MPa, HEOS la prévoit à 158,655 ms depuis PT201,
PR à 160,318 ms. La fenêtre observée se ferme à 169,603 ms. À PT212
aucune des deux lois ne prévoit encore les 20 bar, mais la baisse
maximale dans la fenêtre atteint 19,734 bar pour HEOS et 19,668 bar pour
PR. La [baisse mesurée reste inférieure à 18,8 bar](../trajet/README.md).
À 5,23 MPa, les deux lois prévoient même un passage à 20 bar à PT212
avant la limite de 169,531 ms, à 166,065 ms pour HEOS et 167,868 ms
pour PR.

Ces résultats ne qualifient aucune des lois pour une rupture. Ils
proviennent de 55 couples position et baisse corrélés d’un seul essai.
Le [protocole](protocole.md) a été fixé après consultation des travaux
précédents et avant les simulations, sans ajustement. Le débit de sortie
et les efforts de paroi ne sont pas mesurés ici. La sortie est sonique.
Le [refus E06](../../README.md) reste en vigueur. Aucun changement dans
le moteur de réseau.

## Délais sur la grille de 2 048 cellules

Les 42 passages observés sont prévus dans toutes les variantes. Sur les
13 autres couples, la colonne « Prédits seuls » dénombre les passages
prévus sans passage observé. Les autres sont censurés des deux côtés.
Les EAM et le biais sont en ms. La dernière colonne dénombre les
prévisions avant et après les [plages de sensibilité](../trajet/protocole.md).

| MPa absolus | Loi | Darcy | EAM plafonnée sur 55 | EAM sur 42 | Biais sur 42 | Prédits seuls | Avant / après |
|---:|:---|---:|---:|---:|---:|---:|---:|
| 5,13 | PR | 0 | 4,523 | 2,163 | −1,995 | 4 | 13 / 0 |
| 5,13 | PR | 0,010 | 0,826 | 0,861 | −0,621 | 1 | 1 / 0 |
| 5,13 | HEOS | 0 | 4,726 | 2,339 | −2,333 | 4 | 13 / 0 |
| 5,13 | HEOS | 0,010 | 0,958 | 0,994 | −0,977 | 1 | 1 / 0 |
| 5,23 | PR | 0 | 4,775 | 2,335 | −2,208 | 4 | 14 / 0 |
| 5,23 | PR | 0,010 | 1,180 | 1,116 | −0,963 | 2 | 2 / 0 |
| 5,23 | HEOS | 0 | 5,009 | 2,550 | −2,550 | 4 | 15 / 0 |
| 5,23 | HEOS | 0,010 | 1,398 | 1,321 | −1,321 | 2 | 3 / 0 |

La comparaison par baisse à 5,13 MPa porte sur les seuls passages
communs. Chaque colonne donne l’EAM en ms sans puis avec frottement.
Le témoin parfait emploie la même reconstruction que les deux gaz réels.

| Baisse (bar) | Passages | Gaz parfait | PR | HEOS |
|---:|---:|---:|---:|---:|
| 2 | 10 | 1,234 → 1,290 | 0,318 → 0,340 | 0,209 → 0,162 |
| 5 | 10 | 0,597 → 0,947 | 0,776 → 0,422 | 1,051 → 0,625 |
| 10 | 9 | 2,955 → 1,029 | 3,598 → 1,553 | 3,935 → 1,871 |
| 15 | 7 | 2,440 → 0,582 | 2,984 → 0,931 | 3,204 → 1,127 |
| 20 | 6 | 3,849 → 0,729 | 4,439 → 1,342 | 4,632 → 1,523 |

Le critère fixé exige les 42 passages, une réduction des deux moyennes
globales et aucune hausse de l’EAM à 2 et à 5 bar. Les deux pressions
donnent la même réponse par loi. À 5,23 MPa, l’EAM à 2 bar passe de
0,282 à 0,303 ms pour PR et de 0,267 à 0,220 ms pour HEOS. À 5 bar,
elle diminue pour les deux lois. À 5,13 MPa, le biais à 2 bar passe de
+0,209 à +0,261 ms pour PR. Le frottement accentue un retard moyen.
À ce même niveau, HEOS avec frottement conserve une avance moyenne de
0,145 ms.

## Pourquoi le minimum à la sortie résiste-t-il au raffinement ?

Le [contrôle de l’amorçage](../amorcage/README.md) distingue les deux
étages de Heun et les instants physiques. Les essais sans frottement
réduisent le creux initial, mais dégradent certains temps de passage.
La campagne historique ci-dessous reste inchangée.

## Effet du maillage et de la table

Un [contrôle supplémentaire](raffinement.py), décidé après la campagne
en raison du faible écart à 2 bar, reprend aussi les deux petites baisses
sur les deux premières grilles. Le [relevé en µs](raffinement.csv) donne
l’EAM avec frottement moins l’EAM sans frottement. À 5,13 MPa et 2 bar,
les écarts valent +23,5, +21,7 puis +22,3 µs pour PR et −20,9, −34,1
puis −46,9 µs pour HEOS. Le signe se maintient aux deux pressions et
sur les trois grilles. L’amplitude en HEOS reste sensible au maillage.

Le [rapport complet](resultats.json) inclut les maillages de 512,
1 024 et 2 048 cellules. Écarts absolus moyens et maximaux en µs entre
les 55 délais plafonnés à 5,13 MPa. Sans frottement, la solution par
similitude provient d’une [quadrature directe en pression](../gaz_reel.md).

| Loi | Darcy | 512 → 1 024 | 1 024 → 2 048 | 2 048 contre similitude |
|:---|---:|---:|---:|---:|
| PR | 0 | 25,08 / 134,56 | 10,93 / 66,85 | 6,31 / 29,37 |
| PR | 0,010 | 27,68 / 117,42 | 12,37 / 54,16 | |
| HEOS | 0 | 24,85 / 133,47 | 10,82 / 66,10 | 6,24 / 28,98 |
| HEOS | 0,010 | 27,33 / 116,55 | 12,18 / 53,59 | |

Les deux pressions conservent les mêmes classements entre passages et
censures d’une grille à la suivante. Sans frottement, à 5,23 MPa en PR,
le nombre de prédictions avant la borne basse passe cependant de 13 à
14. Le front reste diffusé. En HEOS à 5,13 MPa sans frottement, le
passage à 2 bar à PT201 arrive à 192,3 µs sur la grille fine, avant même
la tête théorique à environ 227 µs. La pression sonique au repos est
retrouvée à 0,006 Pa près dans les cinq contrôles, mais le minimum
dynamique à la sortie tombe à 1,355 MPa en HEOS contre 1,397 MPa par
similitude. L’écart persiste sur les trois grilles. Les délais relatifs
et les intégrales ne sont donc pas représentatifs de tous les extrema.

Sur 16 384 points distincts des nœuds par loi, les écarts relatifs
maximaux contre CoolProp restent sous 8,1 × 10⁻¹⁰ pour p et 2,1 × 10⁻⁹
pour c. À 512 cellules, diviser par deux le nombre d’intervalles de
table sur chaque axe déplace les délais plafonnés de moins de 0,0002 µs.
À 2 048 cellules, en gaz parfait à 5,13 MPa, les deux implémentations
avec reconstruction de e ou de p diffèrent d’au plus 1,7 µs sur ces
délais. Aucun de ces contrôles ne change les censures.

## Bilans à 171 ms

Grille fine à 5,13 MPa. Les sorties de masse et d’énergie sont positives
dans le tableau. Les impulsions suivent l’axe du tube, de la sortie vers
le fond. Leur somme donne la quantité de mouvement finale en kg·m/s.

| Loi | Darcy | Masse sortie (kg) | Énergie sortie (kJ) | Frontières (N·s) | Paroi (N·s) | Quantité de mouvement finale |
|:---|---:|---:|---:|---:|---:|---:|
| PR | 0 | 1,59221 | 367,722 | −389,161 | 0 | −389,161 |
| PR | 0,010 | 1,22100 | 289,500 | −558,109 | +310,847 | −247,262 |
| HEOS | 0 | 1,58339 | 368,246 | −389,735 | 0 | −389,735 |
| HEOS | 0,010 | 1,21318 | 289,692 | −559,199 | +311,942 | −247,257 |

Les 34 trajectoires, dont huit avec la table réduite et deux en gaz
parfait, ferment leurs bilans discrets à moins de 2 × 10⁻¹³ kg,
9 × 10⁻¹² N·s et 4,3 × 10⁻⁸ J avant arrondi, sous 1,7 × 10⁻¹³ de
chaque contribution nette des frontières en valeur absolue. Ces bilans
emploient les flux du schéma. Sans frottement, sur grille fine, les
écarts aux [flux par similitude](../trajet/bilans.json) ramenés à
171 ms restent sous 0,087 g, 0,024 N·s et 3,11 J aux deux pressions.

## Hypothèses et sources

Les [premiers passages archivés](../trajet/delais.json) proviennent de
l’essai 11 de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer,
H. G. J. Stang et S. W. Løvseth ([SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). L’étude
réutilise ces dates interpolées et leurs bornes, sans retraiter les
signaux. Du capteur PT201 à chacune des voies PT206 à PT216, on
soustrait la date à PT201 pour la même baisse, séparément côté calcul
et côté mesure. Le [score du témoin parfait](../paroi/paroi.py) conserve
le premier passage même si la pression remonte ensuite. La durée maximale
est 169,999 ms moins la date mesurée à PT201 pour ce seuil. On plafonne
les deux délais à cette durée. L’écart absolu plafonné vaut donc zéro
si les deux passages manquent. Cela n’établit aucun accord au-delà de
la fenêtre. Biais signé calcul moins mesure. Les bornes des délais
reflètent la sensibilité à ±1,2 bar et à la cadence d’acquisition, sans
niveau de confiance.

Tube de longueur 61,654 m et de diamètre intérieur 40,8 mm. L’azote pur
est initialement au repos à 283,15 K. La pression de 5,13 MPa du
[tableau 6](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12)
est supposée absolue. La variante à 5,23 MPa teste l’effet de cette
convention. Chaque loi et chaque pression exigent un calcul distinct.
Les [deux facteurs de Darcy](../paroi/README.md) restent imposés.
La valeur 0,010 correspond à un ordre de grandeur en régime turbulent
établi dans un tube lisse. Le développement de la couche limite et
l’histoire du cisaillement sont ignorés. On ne simule ni le disque ni
le jet ni le transfert thermique avec la paroi.

### Énergie et célérité

Le [calcul de propriétés](lois.py) utilise dans CoolProp les modèles
[Peng-Robinson](https://coolprop.org/coolprop/Cubics.html) et
[HEOS pour N₂, équation de référence de Span et al.](https://coolprop.org/fluid_properties/fluids/Nitrogen.html).
Pour un état de masse volumique ρ et d’énergie interne massique e, on
interpole p(ρ,e). Le long d’une isentrope, de = p dρ/ρ². On utilise donc
la [célérité des équations d’Euler pour une loi générale](https://ammar-hakim.org/sj/euler-eigensystem.html).

```text
e = E/ρ − v²/2
c² = (∂p/∂ρ)ₑ + (p/ρ²) (∂p/∂e)ᵨ
```

La table propre à cette étude couvre 2 à 70 kg/m³ et 110 à 245 kJ/kg.
À chaque sommet, CoolProp fournit p, ses deux dérivées premières et sa
[dérivée mixte](https://coolprop.org/coolprop/LowLevelAPI.html#partial-derivatives).
Une [interpolation bicubique](https://coolprop.org/coolprop/Tabular.html#bicubic-interpolation)
d’Hermite utilise ces quatre grandeurs aux quatre sommets, en
coordonnées locales normalisées. Les deux dérivées de la formule de c²
sont celles du même polynôme que la pression. Les températures aux
nœuds et aux points de contrôle dépassent la température critique.
Le code rejette la sortie du rectangle tabulé. Le test hors nœuds
évalue l’approximation de la loi de CoolProp sur un échantillon, sans
donner de borne uniforme ni estimer l’incertitude de la loi physique.

### Intégration et frontières

Le [solveur du tube](tube.cpp) prend pour sens positif celui de la
sortie vers le fond. Il résout les trois équations conservatives
suivantes en unités SI, avec D le diamètre intérieur et f le facteur
de Darcy.

```text
∂t U + ∂x F = S
U = (ρ, ρv, E)       F = (ρv, ρv²+p, (E+p)v)
S = (0, −fρv|v|/(2D), 0)
```

Pendant chaque demi-pas de freinage de durée τ, v devient
v/(1 + τf|v|/(2D)) à ρ et E fixes. L’énergie interne augmente de la
perte d’énergie cinétique. Le flux d’énergie inclut le travail de
pression. Les références énergétiques sont celles par défaut de chaque
loi. Une translation de e modifie l’énergie exportée du produit du
décalage et de la masse sortie. Seuls les écarts à référence commune
sont interprétables.

À la sortie, l’[équation 3 de Munkejord et al.](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16)
donne dv = dp/(ρc) avec notre convention de signe. À partir de la
première cellule, on intègre une détente isentropique jusqu’à v+c = 0.
En posant z = ln(ρ/ρ₁), le système devient

```text
d(ρ,v,e)/dz = (ρ, c, p/ρ).
```

Runge-Kutta d’ordre quatre avance par pas de −0,02 en z. La dernière
fraction du pas est résolue par interpolation sécante entre les deux
signes, avec réintégration jusqu’à |v+c| < 10⁻⁹ m/s. Le calcul exige
une cellule de sortie subsonique et une pression sonique au-dessus de
0,1 MPa. Cette détente locale néglige le frottement entre le centre
de la première cellule et le débouché. L’ensemble de la conduite avec
frottement ne suit pas une isentrope. Au fond, le flux de Rusanov
utilise une image à vitesse opposée.

Le maillage, la limitation minmod, les deux étages de Heun, le CFL
maximal de 0,45 et les interpolations de pression entre centres puis
en temps reprennent le [calcul en gaz parfait](../paroi/README.md).
Les faces intérieures reconstruisent ici ρ, v et e. Le fond n’est pas
atteint par la tête théorique de la détente à 171 ms. Cela ne garantit
pas l’absence de réflexion dans l’essai.

## Rejeu

Depuis ce dossier, avec Python 3.12, NumPy 2.4.3, CoolProp 8.1.0 et
g++ compatible C++17. Le programme C++ temporaire échange des doubles
natifs avec Python sur la même machine. Aucun classeur ni service de
réseau requis. Conserver les dossiers frères et les archives de
référence. L’[étude](etude.py) contrôle leurs empreintes et celle du
protocole. Les [tests](test_reel.py) confrontent aussi la sortie depuis
une cellule en mouvement à une intégration directe en pression avec
CoolProp. La commande finale compare les résultats dans le même
environnement. Les derniers chiffres, notamment ceux des résidus,
peuvent varier sur une autre plateforme.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_reel.py
out=$(mktemp)
nice -n 18 python3 -B etude.py > "$out"
cmp resultats.json "$out"
nice -n 18 python3 -B raffinement.py > "$out"
cmp raffinement.csv "$out"
```
