# Refaire la comparaison sur vingt tés

[Protocole avant calcul](protocole.md) · [Données lues](lectures.csv) ·
[Programme](banc.cpp) · [Résultats et limites](README.md)

## Relevé des expériences

L’[article de Hasegawa, Kawaguchi et Tanaka, 1988, p. 1602 à 1606](https://doi.org/10.1299/kikaib.54.1602)
présente trois longueurs de conduite. Sur la plus longue, 443,2 m,
les points 2 à 6 sont aux fonds des branches 1, 5, 10, 15 et 20,
comptées depuis la sortie. Les points 2′ à 5′ sont dans le tronc.
Le point 7 se trouve à son extrémité fermée. Le robinet d’alimentation
est fermé avant l’essai. Un coup de marteau libère le dispositif de
décharge. Le tableau 1 et la figure 1 sont en page 1603.
La section 3.3 définit le délai depuis la mise à l’atmosphère jusqu’à
une chute de 17 % de la pression initiale. La figure 8 et son commentaire
page 1605 désignent le point 6 pour cette longueur.

Les mesures ne sont disponibles ici que sous forme graphique. Les figures
7a et 7b donnent les délais le long du réseau. On retient les trois
abscisses intermédiaires du groupe 443 m, cercles ouverts pour le témoin,
pleins pour les branches de 5,5 m. Sur la figure 8, lire la famille en
tirets pour 443 m et inclure les triangles. Les marques du témoin et
des bras de 1,5 m se recouvrent en partie, surtout au premier orifice.
Une différence inférieure à deux marges de lecture reste indécidable
sur ce graphique. Les valeurs pixel par pixel ne constituent pas une
nouvelle mesure précise à la milliseconde.

Pour vérifier les [centres estimés](lectures.csv), avec Poppler 26.05.0,
depuis ce répertoire, sans inclure les pages de l’article dans le dépôt.

```sh
set -eu
d=$(mktemp -d)
curl -fLsS 'https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en' -o "$d/1988.pdf"
echo "3124e16cece1a98b41d87a4d14476315a46dcc144487a3fb178534674eefc4c6  $d/1988.pdf" | sha256sum -c -
pdftoppm -scale-to 4500 -f 2 -l 2 -x 700 -y 2290 -W 1900 -H 540 -png "$d/1988.pdf" "$d/plan"
pdftoppm -scale-to 4500 -f 4 -l 4 -x 500 -y 1720 -W 1100 -H 2100 -png "$d/1988.pdf" "$d/fig7"
pdftoppm -scale-to 4500 -f 4 -l 4 -x 1700 -y 1800 -W 1100 -H 1060 -png "$d/1988.pdf" "$d/fig8"
echo "$d"
```

Dans chaque cadrage, x croît vers la droite et y vers le bas, depuis le
coin supérieur gauche. Le [lecteur](comparer.py) interpole les niveaux de
0 et 10 s entre les coins du cadre pour corriger l’inclinaison de la page.
Pour une marque de coordonnées x et y, le temps lu vaut
10 (y₀(x) − y) / (y₀(x) − y₁₀(x)). Une même marque n’est comptée qu’une
fois. Les figures 9 à 11 montrent d’autres regroupements des essais.

## Équations et schéma

Sur chaque conduit, les axes partent de la sortie vers le fond ou du
té vers le fond de sa branche. Les variables conservatives par unité de
volume sont U = (ρ, q, E), avec q = ρv et p = 0,4 (E − q²/(2ρ)).
Les [flux d’Euler du banc E06](../rupture40/methode.md) sont
F = (q, qv + p, v(E+p)). On applique Rusanov au premier ordre, sur les
moyennes des cellules adjacentes, avec vitesse maximale des deux
|v| + √(1,4 p/ρ). Le fond utilise le flux entre le gaz et son miroir.
Sur le tronc et les bras, on traite ensuite le freinage à masse et
énergie constantes par v ← v / (1 + 0,03 Δt |v| / (2D)). Il dissipe de
l’énergie cinétique dans le gaz. Le pas est 0,27 fois la plus petite
maille divisée par la célérité initiale, raccourci si nécessaire à 12 s.

Le té utilise la cellule du tronc contenant le piquage. Du côté tronc,
le flux latéral voit la densité et la pression locales avec une vitesse
normale nulle. L’autre état est celui de la première cellule du bras.
On retire au tronc exactement la masse et l’énergie qui entrent dans le
bras. Le modèle néglige le transport de quantité de mouvement axiale
à travers la face latérale et attribue la réaction transversale au té.
Cette hypothèse n’introduit aucun coefficient de perte au té. Elle ne
décrit ni le champ tridimensionnel ni un mélange résolu dans le raccord.
La taille de cette cellule décroît avec le pas. Pour 220 mailles, il y
a une maille par bras de 1,5 m et trois par bras de 5,5 m. Les deux
grilles suivantes doublent chaque fois ces nombres.

## Décharge à l’atmosphère

[Kage, Okubayashi et Kawagoe, 1993, p. 597](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3)
fournissent les hypothèses du [protocole](protocole.md). Nous employons
ici une contraction isentropique de section relative β = 0,8 (d/D)².
Le flux vient de l’état à l’amont immédiat de cette contraction, de même
section que le tronc. La pression de la contraction ne s’applique donc
pas directement à toute la face de la conduite.

Avec v et a dans la première cellule, le Mach sortant M positif donne
la célérité c = (5a − v)/(5 + M) par l’invariant v − 5a. La vitesse de
frontière est −Mc et la pression statique P = p (c/a)⁷. La relation de débit s’écrit comme suit.

```text
Ptotal = P (1 + M²/5)^(7/2)
Mcol   = min(1, √max(0, 5 ((Ptotal/Patm)^(2/7) − 1)))
φ(M)   = M / (1 + M²/5)³
φ(M)   = β φ(Mcol)
```

La dernière égalité exprime la conservation du débit, à température et
pression totales inchangées entre les deux sections. Sur [0,1], φ croît
et Ptotal décroît car (1 + M²/5)/(5 + M)² décroît. Le cas Ptotal(0)
inférieur ou égal à Patm est exclu. Comme β < 1, une unique racine
subsiste, calculée par 44 dichotomies. Ce calcul permet de quitter le
régime sonique au cours de l’essai. Même pour d = D le modèle conserve
la contraction empruntée à l’article. Ce choix se distingue de la
lèvre libre du [tube isolé](../tube49/README.md).

Les prises sans branche utilisent une interpolation entre centres voisins.
Avec une branche, on lit la dernière cellule du bras fermé. Le rejet
cumule les flux massique et énergétique de sortie sur chaque pas.
Les stocks intègrent les moyennes conservatives sur tous les volumes.
Pour chaque branche, le défaut local est le résidu du stock final
moins le stock initial et le cumul signé au té, en valeur absolue
rapportée au stock initial de ce bras. La trace conserve le maximum
sur les vingt branches. Pour le tronc seul, ces deux colonnes valent zéro.
