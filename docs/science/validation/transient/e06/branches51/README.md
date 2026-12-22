# R21 · Peut-on corriger les délais en réduisant la section de sortie ?

**Passer de 0,80 à 0,62 inverse l’erreur au petit orifice.**
Les neuf délais initialement trop courts sont désormais trop longs.
Au fond de la dernière branche de 5,5 m, le calcul passe de 8,29 à
9,87 s pour environ 9,32 s lus sur la figure. Le premier saut de
pression à la sortie devient aussi plus faible que celui observé
près de l’orifice. La seule modification testée ne résout donc
pas le désaccord.

[Protocole avant le calcul des délais](protocole.md) ·
[Trace des 36 simulations](contraction.csv) ·
[Banc de référence](../branches50/README.md) · [Calcul et contrôles](contraction.py)

## Pourquoi comparer 0,80 et 0,62 ?

Le coefficient de contraction Cc multiplie la section géométrique
de l’orifice. Le banc de référence utilise 0,80, comme
[Kage et al., 1993, p. 597](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3).
[Tanaka et al., 1986, p. 3182 à 3184, § 2.3 et 2.4, fig. 4, 6 et 7](https://www.jstage.jst.go.jp/article/kikaib1979/52/481/52_481_3181/_pdf/-char/en#page=3)
adoptent la valeur théorique 0,62 sur des tubes droits. Ils rapportent
un bon accord au fond à N = 0,07. Leurs longueurs et leur loi de
frottement diffèrent de celles du [banc à vingt tés](../branches50/methode.md).
Ici seul Cc change. Les deux valeurs sont des hypothèses de calcul.
Les auteurs de 1993 reprennent les essais de 1988, sans nouvelle mesure
de débit.

L’interprétation de 591 kPa en pression absolue est fortement étayée
par les rapports de pression de 1986 et les deux calculs qui associent
591 kPa à 101 kPa atmosphériques. La chute de 17 % vaut alors
100,47 kPa et le seuil 490,53 kPa. Le
[rapport expérimental de 1988, p. 1603 et 1604, § 2 et 3.3](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=2)
indique la pression initiale et le rapport de chute. Il ne précise pas
explicitement la référence du capteur ni la température initiale.
Les 288 K viennent des études numériques.

## Délais au petit orifice de 7,4 mm

Le tableau donne les temps en secondes sur 880 mailles du tronc.
Les [lectures](../branches50/lectures.csv) portent sur le premier
passage à 83 % de la pression initiale. La marge de lecture est de
±0,20 s. Y est la longueur de chaque branche, avec Y = 0 pour le
témoin droit.

| Y (m) | Prise | Lecture | Cc = 0,80 | Cc = 0,62 |
|---:|---:|---:|---:|---:|
| 0 | 3 | 6,09 | 5,05 | 6,64 |
| 0 | 4 | 7,13 | 6,15 | 7,51 |
| 0 | 5 | 7,54 | 6,56 | 7,84 |
| 0 | 6 | 7,51 | 6,63 | 7,89 |
| 1,5 | 6 | 7,55 | 7,08 | 8,43 |
| 5,5 | 3 | 7,40 | 6,32 | 8,31 |
| 5,5 | 4 | 8,92 | 7,69 | 9,39 |
| 5,5 | 5 | 9,32 | 8,20 | 9,80 |
| 5,5 | 6 | 9,32 | 8,29 | 9,87 |

Huit des neuf erreurs absolues diminuent. Avec Y = 1,5 m à la prise 6,
l’erreur augmente de 0,47 à 0,88 s. Le retard supplémentaire des bras
longs par rapport au témoin reste dans la plage, 1,98 s contre
1,80 ± 0,40 s lus. La soustraction masque deux passages tardifs.

## Transfert aux autres ouvertures et contrôle numérique

Sur les quinze autres dates, trois erreurs absolues diminuent et douze
augmentent. Les trois désaccords à 0,62 sont tardifs. À N = 0,40,
ils concernent la prise 3 avec les bras longs (+0,225 s) et la prise 6
avec les bras de 1,5 m (+0,240 s). En pleine section, seule cette
dernière prise avec les bras de 1,5 m sort de la plage (+0,213 s).
Les décisions utilisent les valeurs avant arrondi.

Au total **12 dates sur 24** sont dans les plages à 0,62, contre
13 à 0,80. Les deux séries donnent 7 accords sur 12 à la prise 6 et
5 sur 12 aux prises intermédiaires à 0,62. Aucun passage ne manque.
Les quatre différences de délai entre bras longs et témoin à la prise
6 restent dans les plages de ±0,40 s.

L’écart maximal entre grilles successives passe de 0,080 à 0,043 s,
sous le repère final de 0,05 s. **Une décision change** en pleine
section pour Y = 1,5 m à la prise 6. Le retard passe de 0,174 s à
440 mailles à 0,213 s à 880 mailles. Ce cas reste sensible au maillage.
Les neuf désaccords au petit orifice persistent sur les trois grilles.
Le CFL reste inférieur à 0,338 et les défauts relatifs de bilan de
masse et d’énergie restent sous 10⁻¹⁴ pour le réseau et pour les bras.
Ces contrôles portent sur le calcul.

## Le premier front donne un autre indice

Sur la [figure 5 de 1988, p. 1604](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=3),
les premières marques à gauche donnent la chute relative causée par
l’onde incidente à la prise 1, à 0,20 m de la sortie. Les cercles
ouverts et pleins se recouvrent en partie. L’enveloppe réunit le tube
droit et les bras de 5,5 m. Le calcul porte sur la pression statique
dans le tronc juste avant la contraction, à l’instant de l’ouverture.

| N | Lecture à la prise 1 | Sortie à Cc = 0,80 | Sortie à Cc = 0,62 |
|---:|---:|---:|---:|
| 0,07 | 4,18 à 5,16 % | 4,54 % | 3,54 % |
| 0,40 | 23,06 à 28,12 % | 22,76 % | 18,07 % |

À 0,62 le modèle donne une onde plus faible que les deux plages.
À 0,80, la petite ouverture reste dans la plage. La plus grande est
juste en dessous et y entre si on élargit la lecture de 12 à 16 pixels.
Ce changement ne modifie aucun autre classement de ce tableau.
Le calcul idéal à la sortie ignore le trajet jusqu’au capteur, la
course du dispositif et la réponse instrumentale. Il ne permet pas
de déterminer le débit réel.

La [loi de sortie](../branches50/methode.md) se simplifie au repos
initial. Pour β = Cc (d/D)², résoudre M [6/(5 + M²)]³ = β sur [0,1].
Le rapport P/p₀ vaut [5/(5 + M)]⁷. Vérifier que la pression
totale P (1 + M²/5)^(7/2) atteint au moins 101 × 1,2^(7/2) kPa, condition
du col sonique. La chute affichée vaut 1 − P/p₀.

Pour retrouver les marques, reprendre le PDF et l’empreinte de la
[méthode de lecture](../branches50/methode.md) avec ce cadrage.

```sh
pdftoppm -scale-to 4500 -f 3 -l 3 -x 1740 -y 2000 -W 1200 -H 975 -png "$d/1988.pdf" "$d/fig5"
```

Vers x = 189 pixels, les graduations 0,5, 0,05 et 0,005 se trouvent
à y ≈ 86, 446 et 806 pixels depuis le haut. Les centres estimés,
témoin puis bras longs, sont 462 et 453 pour N = 0,07, 195 et 188
pour N = 0,40. Prendre les extrêmes élargis de 12 pixels puis convertir
par 0,5 × 10^((86 − y)/360). Cette plage décrit la lecture graphique.

## Quelles mesures permettraient de départager les causes ?

Sur un autre tube droit,
[Tanaka et Hasegawa, 1986, p. 773 à 776, fig. 2, 3 et 8](https://www.jstage.jst.go.jp/article/kikaib1979/52/474/52_474_772/_pdf/-char/en#page=2)
décomposent le délai au voisinage du fond. À petite ouverture, la
baisse après le passage des ondes en occupe la majeure partie.
La suite utile sur le montage de 1988 serait de comparer séparément
ce premier saut et la pente qui suit, avec la course d’ouverture, le
débit rejeté et les températures du gaz et de la paroi synchronisés.

Un témoin thermique distinct existe.
[Kagawa et al., 1992, p. 658 à 660, fig. 3 à 5 et 7](https://www.jstage.jst.go.jp/article/sicetr1965/28/6/28_6_655/_pdf/-char/en#page=4)
présentent trois pressions et quatre variations de température à la
décharge de 591,9 à 101,4 kPa. Acquisition au pas de 1 ms, chambre
de 196 cm³, tube de 8,9 m de diamètre intérieur 4 mm, restriction
de section efficace 1,8 mm² à 0,25 m de la chambre. Les auteurs
rapportent des baisses d’environ 70 K dans la chambre, 40 K juste
avant la restriction et 10 K après. Cette expérience sans branche
permet d’examiner l’échange thermique local. Sa géométrie empêche
de transposer directement ces valeurs au réseau de 443,2 m.

**Le refus R21 reste nécessaire.** Ce banc d’air à pression modérée
ne qualifie ni une rupture à deux lèvres ni le moteur de réseau.

## Rejeu

Les contrôles rapides requièrent Python 3 standard, la trace de cette
campagne et le dossier voisin `branches50`.

```sh
python3 -B -m unittest -v test_contraction.py
python3 -B contraction.py
```

Le rejeu scientifique requiert aussi G++ avec C++17 (ici G++ 12.2.0).
[Le préparateur](preparer.py) vérifie l’empreinte du
[banc source](../branches50/banc.cpp) puis produit une copie de travail
avec Cc = 0,62 et la colonne Cc. Les mesures ne sont lues qu’après le
calcul. Le test du rejeu compare toutes les colonnes aux valeurs
conservées avec une tolérance relative de 10⁻⁸ ou absolue de 10⁻¹⁰.

```sh
set -eu
d=$(mktemp -d)
python3 -B preparer.py > "$d/banc.cpp"
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off "$d/banc.cpp" -o "$d/banc"
"$d/banc" > "$d/contraction.csv"
REJEU_CC="$d/contraction.csv" python3 -B -m unittest -v test_contraction.py
python3 -B contraction.py "$d/contraction.csv"
```
