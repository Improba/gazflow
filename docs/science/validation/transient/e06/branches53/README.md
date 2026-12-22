# R21 · Le débit local suffit-il à expliquer les délais de décharge ?

**Les 24 passages calculés arrivent trop tard** avec cette loi d’échange
et une paroi maintenue à 288 K. Pour l’orifice de 7,4 mm et vingt bras
de 5,5 m, la pression chute de 17 % à la prise 6 après **11,08 s**
contre environ **9,32 s** sur le graphique expérimental. Le tube sans
branche présente déjà un retard de 1,35 s. Dans les huit configurations
avec branches, le tronc fournit plus de 98,5 % de la chaleur nette
reçue par le gaz sur la grille fine.

[Protocole avant calcul](protocole.md) · [Mesures et géométrie](../branches50/methode.md) ·
[Loi locale](convection.inc) · [36 simulations](debit.csv) · [Contrôles](test_debit.py)

## Comparaison des délais

On reprend le banc de décharge d’air à 591 kPa de Hasegawa, Kawaguchi
et Tanaka (1988). Le calcul conserve la contraction de 0,80 et le
frottement de Darcy de 0,03. Seul le coefficient d’échange de la
[paroi à température imposée](../branches50/thermique.md) change.
Aucun délai expérimental n’intervient dans sa détermination.

À la prise 6, à 432,1 m de la sortie puis au fond du bras de longueur Y,
chaque paire donne **lecture / calcul** en secondes. N est le rapport
nominal des sections de l’ouverture et du tube. La dernière colonne
compare l’effet des bras longs au témoin à ouverture identique. Les
différences sont calculées avant arrondi sur la grille de 880 cellules.

| N | Témoin | Y = 1,5 m | Y = 5,5 m | Différence entre bras longs et témoin |
|---:|---:|---:|---:|---:|
| 0,07 | 7,51 / 8,86 | 7,55 / 9,47 | 9,32 / 11,08 | 1,80 / 2,22 |
| 0,24 | 4,34 / 5,63 | 4,64 / 6,01 | 5,71 / 7,02 | 1,37 / 1,39 |
| 0,40 | 4,05 / 5,29 | 4,19 / 5,64 | 5,08 / 6,59 | 1,03 / 1,30 |
| 1,00 | 3,87 / 5,10 | 4,00 / 5,45 | 4,84 / 6,35 | 0,97 / 1,25 |

Aucune des 12 dates au point 6 ni des 12 dates aux prises 3 à 5
ne rentre dans la marge graphique de ±0,20 s. Les retards vont de
0,442 à 1,918 s. Par rapport au [calcul adiabatique](../branches50/README.md)
qui obtenait 13 accords sur 24, l’erreur absolue se réduit seulement
à la prise 3 pour N = 0,07 sur le témoin et avec les bras longs.
Elle augmente pour les sept autres dates de cette ouverture et les
quinze dates des autres ouvertures. Les quatre différences sont
positives. Celle à N = 0,07 dépasse la marge de ±0,40 s de 0,023 s,
soit environ deux pixels. Ce désaccord est plus fragile que celui des
dates elles-mêmes. Le [rapport détaillé](debit.py) donne chaque date,
les écarts de grille et les décisions.

## Origine de la chaleur calculée

Dans chaque cellule après freinage, le débit massique par unité de
section détermine Re = |ρu| D / μ. Le [protocole](protocole.md) fixe
les propriétés et la corrélation de Nusselt issue des
[équations 10, 12 et 13 de Munkejord et al.](https://www.pvv.org/~stm/dring/depress-mix-exp.pdf#page=14).
Pour le gaz parfait du banc, Pr vaut 0,7311. Le coefficient h passe
de 3,28 W/(m² K) à faible débit à 182 W/(m² K) pour Re = 100 000
lorsque la paroi chauffe le gaz. Pendant l’échange seul, la masse
et l’impulsion restent constantes. Avec C = ρ cv, l’énergie reçue
par unité de volume vaut C (288 − T) [1 − exp(−4 h Δt / (D C))].
Cette intégration est exacte pour l’étape locale à propriétés figées.

Pour N = 0,07 et Y = 5,5 m à l’arrêt sur la grille fine, le gaz a
reçu 34,48 kJ et rejeté 0,446 kg à la sortie. L’apport de chaleur
soutient la pression et prolonge la vidange jusqu’au seuil. Les
durées diffèrent selon les variantes. Le tableau distingue le bilan
signé des parts de chaleur en valeur absolue, obtenues en sommant
|ΔQ| sur les cellules et les pas de temps de chaque partie.

| Partie | Chaleur nette (J) | Re maximal | Re < 2 300 | 2 300 à < 3 000 | 3 000 à < 10 000 | Re ≥ 10 000 |
|---|---:|---:|---:|---:|---:|---:|
| Tronc | 33 972 | 126 075 | 0,48 % | 0,30 % | 5,46 % | 93,76 % |
| Vingt bras | 504 | 34 415 | 98,92 % | 0,15 % | 0,64 % | 0,30 % |

La formule de Dittus-Boelter intervient dès Re = 3 000 dans la
corrélation reprise. Sa [plage usuelle](https://www.et.byu.edu/~vps/ME340/TABLES/8.5.pdf#page=1)
suppose Re > 10 000, un tube lisse long de plus de 60 diamètres,
des écarts de température modérés et un écoulement établi. La
troisième classe mesure la part extrapolée en Reynolds. La dernière
classe ne garantit pas les autres conditions. Un bras de 1,5 m ne
mesure que 54 diamètres. Les fronts, les tés et les inversions de
débit perturbent aussi le développement des profils. Le palier
Nu = 3,66 prolonge jusqu’au repos un modèle laminaire établi et
omet la convection naturelle. Les propriétés de transport sont
figées près de la température initiale et la paroi ne refroidit pas.
Les [mesures distinctes sur air pulsé](../detente/experience42/README.md)
illustrent les limites d’une estimation instantanée à partir du débit.

## Contrôles et portée

Les 24 dates sont atteintes et tardives sur les trois grilles.
L’écart maximal entre grilles successives passe de 0,143 à 0,072 s.
**Huit derniers écarts dépassent 0,05 s** avant arrondi. À N = 1,
les trois dates au point 6 sont concernées. À N = 0,40, il s’agit
des prises 4 du témoin et des bras longs, de la prise 5 des bras
longs et des prises 6 des deux montages avec bras. Sur le témoin
à la prise 4, l’écart vaut 0,050005 s. Pour N = 0,07 et Y = 5,5 m,
la chaleur nette dans les bras passe de 422 à 452 puis 504 J.
La répartition locale reste sensible au maillage malgré la stabilité
du signe des erreurs sur les délais.

Le CFL maximal est inférieur à 0,380. Les défauts relatifs de masse
et d’énergie à l’arrêt restent sous 1,5 × 10⁻¹⁴ pour le réseau et
2,1 × 10⁻¹⁴ pour chaque bras. Le bilan d’énergie retranche la chaleur
signée du stock final augmenté du rejet. Ces contrôles ne valident
pas la loi thermique.

Pour distinguer l’influence de la paroi de celle de la
[contraction](../branches51/README.md), il faudrait d’abord suivre
simultanément la température du gaz et de la paroi dans le tronc,
la course du dispositif et le débit à la sortie sur le témoin droit.
La répartition calculée motive ce choix de mesure sans établir la
cause du retard réel. **Le [refus R21](../README.md) demeure** pour
les ruptures hors domaine. Ce banc autonome ne modifie pas le moteur.

## Rejeu

Depuis ce dossier, avec Python 3 standard et le dossier voisin
`branches50`, vérifier les traces et afficher les 24 confrontations.

```sh
python3 -B -m unittest -v test_debit.py
python3 -B debit.py
```

Le [préparateur](preparer.py) contrôle l’empreinte du
[banc C++](../branches50/banc.cpp) avant d’y insérer la loi locale
et ses diagnostics. Au démarrage, six valeurs de h sont contrôlées
du repos au régime turbulent, en chauffage et refroidissement.
Le rejeu avec G++ compare les 30 champs de chaque ligne à la trace
conservée, à 10⁻⁸ près relativement ou 10⁻¹⁰ dans l’unité du champ.

```sh
set -eu
d=$(mktemp -d)
python3 -B preparer.py > "$d/banc.cpp"
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off "$d/banc.cpp" -o "$d/banc"
"$d/banc" > "$d/debit.csv"
REJEU_DEBIT="$d/debit.csv" python3 -B -m unittest -v test_debit.py
python3 -B debit.py "$d/debit.csv"
```
