# R21 · Décharge d’air sur vingt branches fermées

**Le surcroît de délai dû aux branches de 5,5 m est mieux reproduit
que les délais eux-mêmes.** À la plus petite ouverture, le calcul
place la chute de pression de 17 % à 8,29 s au fond de la dernière
branche, contre environ 9,32 s sur le graphique expérimental. Le
témoin sans branche arrive lui aussi trop tôt. Retrancher le temps
du témoin masque donc une grande partie de l’erreur.

[Sensibilité à la contraction](../branches51/README.md) · [Sensibilité thermique](thermique.md) · Le maintien de la paroi à 288 K inverse le sens de l’écart au petit orifice.

[Protocole avant calcul](protocole.md) · [Mesures et méthode](methode.md) ·
[Coordonnées des marques](lectures.csv) · [Trace des 36 calculs](trace.csv) ·
[Rejeu](#rejeu)

[Hasegawa, Kawaguchi et Tanaka, 1988, fig. 1, 7 et 8](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=2)
ont déchargé de l’air comprimé à l’atmosphère depuis une conduite
fermée à l’autre bout. Sur la ligne de 443,2 m, vingt piquages relient
le tronc à des branches de même longueur. Un montage sans branches
sert de témoin. La pression initiale est de 591 kPa, prise en absolu.
Le [calcul autonome](banc.cpp) résout les équations d’Euler avec
frottement et paroi adiabatique. L’orifice s’ouvre instantanément.

## Délai au fond de la dernière branche

Le point 6 est à 432,1 m de la sortie le long du tronc, puis à la
distance Y du té. Chaque paire donne en secondes **lecture / calcul**,
sur 880 mailles du tronc. N est le rapport nominal des sections
d’orifice et de conduite. La dernière colonne compare les délais
avec Y = 5,5 m et Y = 0 sur une même ouverture.

| N | Sans branche | Y = 1,5 m | Y = 5,5 m | Retard dû aux bras de 5,5 m |
|---:|---:|---:|---:|---:|
| 0,07 | 7,51 / 6,63 | 7,55 / 7,08 | 9,32 / 8,29 | 1,80 / 1,66 |
| 0,24 | 4,34 / 4,30 | 4,64 / 4,59 | 5,71 / 5,36 | 1,37 / 1,06 |
| 0,40 | 4,05 / 4,06 | 4,19 / 4,33 | 5,08 / 5,06 | 1,03 / 1,00 |
| 1,00 | 3,87 / 3,93 | 4,00 / 4,19 | 4,84 / 4,89 | 0,97 / 0,96 |

Les quatre retards dus aux bras longs sont positifs et compatibles
avec les différences de lecture à ±0,40 s. En revanche, seuls **8 des
12 délais** sont dans les plages à ±0,20 s. Les trois dates à N = 0,07
et celle à N = 0,24 avec Y = 5,5 m sont trop précoces. La petite
ouverture donne un écart de 1,03 s avec les bras longs, contre 0,89 s
sans bras. Sur les trois grilles, le même écart de l’ordre d’une
seconde subsiste déjà sans jonction. Le corriger uniquement par une
loi de té laisserait donc le témoin en défaut.

## Où apparaît l’écart ?

La figure 7 permet d’examiner trois autres positions, avec la même
convention de lecture et les mêmes unités.

| N | Y (m) | Prise 3 à 99,8 m | Prise 4 à 210,6 m | Prise 5 à 321,3 m |
|---:|---:|---:|---:|---:|
| 0,07 | 0 | 6,09 / 5,05 | 7,13 / 6,15 | 7,54 / 6,56 |
| 0,07 | 5,5 | 7,40 / 6,32 | 8,92 / 7,69 | 9,32 / 8,20 |
| 0,40 | 0 | 1,14 / 1,19 | 3,09 / 3,06 | 3,97 / 3,91 |
| 0,40 | 5,5 | 1,46 / 1,53 | 3,82 / 3,82 | 5,08 / 4,87 |

Sur ces douze dates supplémentaires, **cinq** sont dans la plage.
Les six temps de la petite ouverture sont trop courts, de 0,98 à
1,23 s. Le septième désaccord est à la prise 5 avec N = 0,40 et Y = 5,5 m.
Au total, **13 sur 24** sont dans la plage et **11 sont trop précoces**.
Toutes les dates ont été atteintes. Les deux séries échouent donc au
critère fixé avant calcul.

La décision emploie les valeurs avant arrondi. Un contrôle exploratoire
décale chaque marque d’un pixel vers le haut puis vers le bas. Deux
décisions sont sensibles à cette variation, le dernier désaccord à la
prise 5 (écart de 0,202 s) et l’accord à la prise 6 pour N = 1 et
Y = 1,5 m (écart de 0,196 s). Le constat sur la petite ouverture
reste inchangé.

## Raffinement et conservation

Sur les 24 confrontations, l’écart maximal entre calculs successifs
passe de 0,085 s (220 puis 440 mailles) à 0,046 s (440 puis 880 mailles).
Les 24 décisions sont stables sur les deux dernières grilles. Le
dernier écart respecte le repère de 0,05 s. Ces comparaisons entre
grilles ne bornent pas l’erreur vis-à-vis de la solution continue.
La durée sonique calculée peut rester plus sensible à la grille que
les délais contrôlés. À N = 0,40, Y = 5,5 m, elle passe de 3,22 s à
3,13 s entre les deux dernières grilles.

Pour N = 0,07 et Y = 5,5 m sur la grille fine, le calcul laisse
2,026 kg dans les conduites et en rejette 0,340 kg à l’arrêt. Les
énergies correspondantes valent 395,0 et 94,0 kJ. Le CFL maximal des
36 calculs est inférieur à 0,356. Les défauts relatifs de bilan à
l’arrêt restent sous 4,4 × 10⁻¹⁵ pour le réseau et 1,6 × 10⁻¹⁴ pour
chacune des branches, en masse et en énergie. Ce sont des contrôles
numériques. L’expérience ne contrôle pas ces masses et ces énergies.

## Portée

Le banc ajoute des délais mesurés après une détente importante à
plusieurs branches d’un même réseau. Il manque la loi d’ouverture
mesurée, les séries brutes synchronisées, les températures de gaz
et de paroi et un bilan du débit rejeté. Le coefficient de contraction
et le frottement viennent d’[une étude numérique de 1993](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3)
qui connaissait déjà ces expériences. On ne peut pas attribuer
l’avance sur le petit orifice à une cause unique. Une prochaine
comparaison devrait isoler les effets de la paroi et du débit de
sortie sur le témoin droit avant d’examiner leur transfert au réseau.

Même en pleine section, une décharge par une extrémité équipée
d’un dispositif d’ouverture ne reproduit pas une rupture à deux
lèvres. L’air à 591 kPa ne caractérise pas le gaz naturel à haute
pression. **Le [refus R21](../README.md) demeure nécessaire.**
Aucun calcul du moteur de réseau n’intervient ici.

## Rejeu

Depuis ce dossier, le contrôle rapide utilise la bibliothèque standard
Python et vérifie les lectures, les bilans, les trois grilles, les
décisions et les cas de rejet sur la trace conservée.

```sh
python3 -B -m unittest -v test_branches.py
python3 -B comparer.py
```

Le rejeu scientifique requiert aussi un compilateur C++17 (ici G++ 13.3).
Le programme n’a pas accès aux valeurs expérimentales. Il imprime une
ligne par configuration et par grille, avec des temps en secondes. Les
tests comparent toutes les grandeurs au rejeu avec une tolérance relative
de 10⁻⁸ ou absolue de 10⁻¹⁰ pour les très petites valeurs.

```sh
set -eu
d=$(mktemp -d)
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off banc.cpp -o "$d/banc"
"$d/banc" > "$d/trace.csv"
REJEU_E06="$d/trace.csv" python3 -B -m unittest -v test_branches.py
python3 -B comparer.py "$d/trace.csv"
```
