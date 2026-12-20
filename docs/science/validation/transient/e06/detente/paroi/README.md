# R21 · Effet du frottement sur le premier trajet d’une détente d’azote

**Le frottement retarde les fortes baisses, mais dégrade les délais des
baisses de 2 et 5 bar.** À 5,13 MPa, l’erreur absolue moyenne sur les
42 mêmes passages mesurés passe de 2,026 à 0,954 ms. À PT212, le
témoin avec frottement ne franchit plus 20 bar de baisse dans la fenêtre.
Il atteint pourtant **19,264 bar** contre moins de **18,8 bar** mesurés.
La disparition d’un passage prématuré ne garantit donc pas que la
pression soit bien reproduite.

Les [74 ms d’avance minimale observés en HEOS](../trajet/README.md)
motivent l’essai. Ici les deux calculs utilisent le gaz parfait. Aucune
conclusion sur l’effet quantitatif du frottement en HEOS ni sur
l’origine unique de l’écart ne peut en être tirée.

## Comparaison des délais

Les [résultats détaillés](resultats.json) incluent les trois maillages.
Sur le plus fin (2 048 cellules), les 42 passages observés sont aussi
prédits dans chaque variante. Sur les 13 autres cas, une prédiction
avant la fin de fenêtre compte comme une avance minimale. Une double
censure contribue pour zéro à l’erreur absolue moyenne (EAM) plafonnée
sur 55. L’EAM et le biais sur 42 utilisent seulement les passages communs.
Le biais est signé calcul moins mesure. Toutes les durées sont en ms.

<!-- chiffres:paroi -->
| MPa absolus | Darcy | EAM sur 55 plafonnée | EAM sur 42 | Biais sur 42 | Prédits seuls | Doubles censures | Avant / après les bornes |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 5,13 | 0 | 4,208 | 2,026 | −1,092 | 4 | 9 | 9 / 11 |
| 5,13 | 0,010 | 0,728 | 0,954 | +0,465 | 0 | 13 | 0 / 13 |
| 5,23 | 0 | 4,411 | 2,137 | −1,284 | 4 | 9 | 12 / 7 |
| 5,23 | 0,010 | 0,893 | 1,030 | +0,125 | 1 | 12 | 1 / 9 |
<!-- fin:paroi -->

À 5,13 MPa, les treize retards hors des [plages de sensibilité
de ±1,2 bar](../trajet/protocole.md) avec frottement portent sur les
deux baisses les plus faibles. Ces plages ne sont pas des intervalles
de confiance. Les retours au-dessus du seuil ne retirent pas le premier
passage. La ventilation suivante isole les délais réellement comparables.

| Baisse (bar) | Passages communs | EAM sans frottement (ms) | EAM avec frottement (ms) | Retards hors plage avec frottement |
|---:|---:|---:|---:|---:|
| 2 | 10 | 1,234 | 1,290 | 8 |
| 5 | 10 | 0,597 | 0,946 | 5 |
| 10 | 9 | 2,954 | 1,028 | 0 |
| 15 | 7 | 2,440 | 0,582 | 0 |
| 20 | 6 | 3,849 | 0,729 | 0 |

Les quatre prédictions sans passage mesuré deviennent quatre doubles
censures à 5,13 MPa. Sans frottement, à PT212 le calcul prédit 20 bar
à 98,173 ms depuis PT201. À PT213 les délais sont de 122,642 et
147,463 ms pour 15 et 20 bar. À PT214 la baisse de 15 bar vient à
163,644 ms. Les limites correspondantes sont 169,603 ms pour 15 bar
et 169,531 ms pour 20 bar. Avec frottement à 5,23 MPa, la prédiction
de 15 bar à PT213 réapparaît à 163,729 ms. À PT212, la baisse maximale
calculée atteint alors 19,639 bar sur la fenêtre du seuil de 20 bar.

## Convergence et bilans

Écarts absolus entre les 55 délais plafonnés à 5,13 MPa, en µs.
Le témoin sans frottement est aussi comparé à la solution par similitude.
Pour chacune des deux pressions et des deux valeurs de Darcy,
aucun classement entre passage et censure ne change avec le maillage.

| Cellules | Darcy | Moyenne / maximum contre la grille précédente | Moyenne / maximum contre la solution exacte |
|---:|---:|---:|---:|
| 512 | 0 | | 35,45 / 234,52 |
| 1 024 | 0 | 24,07 / 138,44 | 16,05 / 96,08 |
| 2 048 | 0 | 10,44 / 66,36 | 6,26 / 29,72 |
| 512 | 0,010 | | |
| 1 024 | 0,010 | 28,31 / 111,82 | |
| 2 048 | 0,010 | 12,49 / 53,58 | |

Ces écarts décroissent sans borner l’erreur de la solution avec
frottement. **Le front est encore diffusé.** Sans frottement, à PT201,
le niveau de 2 bar arrive à 198,2 µs sur la grille fine, avant même
la tête analytique à 233,2 µs. Une partie de cette erreur se retranche
dans les délais. Le nombre de retards hors plage sans frottement à
5,13 MPa vaut 11, 12 puis 11 contre 9 en solution exacte. La pression
minimale à la sortie sans frottement reste proche de 1,387 MPa sur les
trois grilles, contre 1,432 MPa analytiquement. Le raffinement améliore
les intégrales sans corriger cet extremum du démarrage.

À 171 ms, sur la grille fine à 5,13 MPa, les contributions signées
aux stocks sont la somme du flux gauche moins le flux droit intégré et
de l’effort de paroi intégré. L’énergie sortante inclut le travail de
pression. La convention de signe est précisée plus bas.

| Darcy | Masse sortie (kg) | Énergie sortie (kJ) | Impulsion des frontières (N·s) | Impulsion de paroi (N·s) | Quantité de mouvement finale (kg·m/s) |
|---:|---:|---:|---:|---:|---:|
| 0 | 1,56760 | 384,261 | −378,733 | 0 | −378,733 |
| 0,010 | 1,20279 | 302,395 | −549,995 | +309,508 | −240,487 |

La solution analytique sans frottement donne 1,56768 kg et 384,264 kJ.
Les six bilans discrets ferment avant arrondi à moins de 10⁻¹² kg,
10⁻¹¹ N·s et 10⁻⁷ J. Ils utilisent les flux du schéma et vérifient sa
comptabilité. Il n’y a ici aucune mesure indépendante de débit sortant,
de cisaillement ou d’état sonique.

## Périmètre et provenance

Le [protocole](protocole.md) a été fixé après consultation des écarts
précédents et avant le calcul. Les deux valeurs de frottement étaient
fixées à l’avance. Les onze voies et les cinq baisses proviennent toutes
du même essai. Les 55 délais sont corrélés. Cette étude autonome ne
modifie ni le moteur de réseau ni le [refus E06](../../README.md).

Les [premiers passages archivés](../trajet/delais.json) sont dérivés des
[mesures de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang
et S. W. Løvseth, SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Le calcul
réutilise les positions à 10 °C, les dates interpolées et leurs plages de
sensibilité. Aucune lecture des signaux bruts. Le [tableau 6 de l’article](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12)
donne 5,13 MPa et 10 °C pour l’essai 11. Le [témoin initial](../README.md)
précise la conversion en pression absolue supposée et les constantes.

## Choix du frottement

Le tube de longueur 61,654 m et de diamètre intérieur 40,8 mm est modélisé
à section constante. Le [dispositif réel, §2 et tableau 3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=4)
a une ouverture de diamètre supérieur à celui du tube et une rugosité
moyenne Ra de 0,2 à 0,3 µm. Ra ne donne pas directement la rugosité
équivalente en grains de sable. On utilise le tuyau lisse pour estimer
un ordre de grandeur.

La masse volumique idéale au repos vaut environ 61 kg/m³. À titre
d’échelle, 20 m/s avec ce diamètre et 17,8 µPa·s donnent Re ≈ 2,8 × 10⁶.
Cette vitesse est illustrative et la viscosité est la [limite à faible
pression à 300 K, Huber, NIST](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=926439).
Dans la [corrélation de Colebrook pour écoulement turbulent établi](https://engineering.purdue.edu/~wassgren/teaching/ME30900/NotesAndReading/PipeFlows_PipeSystems_LectureNotes.pdf#page=2),
la limite lisse donne 1/√f = −2 log₁₀(2,51/(Re √f)). Pour f = 0,010,
les deux côtés valent environ 10 et 10,1. Ce [facteur de Darcy vaut
quatre fois celui de Fanning](https://personalpages.manchester.ac.uk/staff/david.d.apsley/lectures/turbbl/friction.pdf#page=6),
soit ici 0,0025 pour Fanning. Ce choix constant, même au démarrage,
ignore les variations de régime, le développement de la couche limite
et les effets instationnaires. La source est nulle au repos. Les auteurs
de l’[article, §3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=11)
emploient Friedel et incluent les transferts thermiques. Ce banc ne
reproduit pas leur calcul.

## Équations et schéma

L’[intégrateur](euler.py) oriente x et v de l’ouverture vers le fond.
La vitesse de décharge est donc négative. Le gaz est parfait,
monophasique, au repos à 283,15 K, avec γ = 1,4 et R ≈ 296,803 J/(kg K).
Le modèle ajoute aux [flux d’Euler](https://www.clawpack.org/riemann_book/html/Euler.html)
un effort de paroi dans l’équation de quantité de mouvement.

```text
∂t U + ∂x F = S                  E = p/(γ−1) + ρv²/2
U = (ρ, ρv, E)                   F = (ρv, ρv²+p, (E+p)v)
S = (0, −f ρv|v|/(2D), 0)
```

La contrainte opposée à v, de module fρv²/8, agit sur un périmètre
rapporté à l’aire de 4/D. Sur un sous-pas τ, on divise v par
1 + τf|v|/(2D) à densité constante. L’énergie cinétique perdue accroît
l’énergie interne. Le tube fixe est adiabatique. L’énergie totale reste
constante durant ce freinage.

L’ouverture totale instantanée déclenche une détente. À chaque étage
on raccorde la première cellule à la face de sortie par une détente
isentropique locale. Avec c² = γp/ρ, l’invariant v − 2c/(γ−1) donne
c* = [2c − (γ−1)v]/(γ+1), v* = −c* et p* = p(c*/c)^(2γ/(γ−1)).
On exige |v| < c dans cette cellule et p* > 0,1 MPa à la face.
Cette fermeture approxime le dernier demi-volume. Elle ne modélise
ni le disque ni le jet. Le fond reçoit le flux de Rusanov contre l’état
miroir de la dernière cellule.

Les pentes intérieures de ρ, v et p utilisent minmod sur les différences
divisées entre centres. Elles sont nulles aux deux extrémités. Aux
faces intérieures le flux est la moyenne des deux flux reconstruits
moins la moitié du saut de U multiplié par le maximum local de |v| + c.
Deux étages de Runge-Kutta explicite (Heun) sont encadrés de deux
demi-pas de freinage. Le pas fixe est choisi avec 2c₀ et la plus petite
cellule pour garder le CFL sous 0,45 aux deux étages. Le maillage est
resserré à la sortie pour résoudre PT201 à 80 mm.

La [comparaison](paroi.py) interpole en espace entre centres, puis en
temps entre deux pas. Pour chaque baisse, les délais ont pour origine
leur propre passage à PT201 côté mesure et côté calcul. La durée
observable est 169,999 ms moins la date mesurée à PT201. Le calcul à
171 ms couvre chaque durée augmentée de la date simulée à PT201 et
reste en deçà de L/c₀ ≈ 179,744 ms. Pour 5,23 MPa, multiplier ρ, p et E
par 5,23/5,13 conserve v, c, les flux à ce même facteur près et la
condition de sortie sonique. Les deux pressions partagent donc le même
calcul de p/p₀. Les bilans concernent 5,13 MPa.

## Rejeu

Depuis ce dossier, Python 3.12 et NumPy 2.4.3. Les commandes n’exigent
ni CoolProp ni classeur. Les tests relisent l’archive et recoupent les
résultats du cas idéal avec [l’étude antérieure](../trajet/README.md).
La commande suivante recalcule les six trajectoires et compare le JSON
sur le même environnement. Les derniers chiffres des résidus peuvent
changer avec les bibliothèques numériques.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_paroi.py
out=$(mktemp)
nice -n 18 python3 -B paroi.py > "$out"
cmp resultats.json "$out"
```
