# Une paroi à température fixe corrige-t-elle l’avance au petit orifice ?

**Les deux échanges testés retardent trop le passage.** Sur les neuf
délais du petit orifice, la chute de pression à 17 % était systématiquement
précoce dans le [banc adiabatique](README.md). Les neuf passages deviennent
tardifs avec chaque hypothèse thermique. Aucun ne rentre dans la plage
de lecture de ±0,20 s. Pour les trois ouvertures plus grandes, chacune
des quinze erreurs absolues augmente.

[Protocole complémentaire avant ces deux calculs](complement.md) ·
[Trace à 25 W/(m² K)](paroi-25.csv) · [Trace à 100 W/(m² K)](paroi-100.csv)

## Temps en secondes sur la grille fine, petit orifice

| Prise | Y (m) | Lecture | Adiabatique | h = 25 | h = 100 |
|---:|---:|---:|---:|---:|---:|
| 3 | 0 | 6,09 | 5,05 | 6,45 | 6,79 |
| 4 | 0 | 7,13 | 6,15 | 7,95 | 8,30 |
| 5 | 0 | 7,54 | 6,56 | 8,52 | 8,86 |
| 6 | 0 | 7,51 | 6,63 | 8,61 | 8,96 |
| 6 | 1,5 | 7,55 | 7,08 | 9,24 | 9,58 |
| 3 | 5,5 | 7,40 | 6,32 | 8,19 | 8,53 |
| 4 | 5,5 | 8,92 | 7,69 | 10,06 | 10,41 |
| 5 | 5,5 | 9,32 | 8,20 | 10,77 | 11,11 |
| 6 | 5,5 | 9,32 | 8,29 | 10,89 | 11,23 |

## Échange et bilan

Après le freinage du [schéma initial](methode.md), on garde la masse et
la quantité de mouvement de chaque cellule fixes pendant l’échange.
La température du gaz vaut T = p/(287 ρ) et sa capacité thermique
volumique C = ρ × 287 / 0,4. Une paroi infiniment capacitive à 288 K
chauffe ou refroidit le gaz par unité de volume au taux 4h (288 − T)/D.
L’intégration exacte de cette seule étape locale ajoute à E la quantité
C (288 − T) [1 − exp(−4h Δt/(DC))]. La chaleur comptée positive vers
le gaz somme ces gains signés multipliés par les volumes. Le calcul du
bilan inclut cette contribution dans chaque bras et sur tout le réseau.

À la dernière prise pour Y = 5,5 m et N = 0,07, les bilans à l’arrêt
donnent 31,23 puis 35,99 kJ reçus de la paroi. À densité donnée,
l’apport de chaleur soutient la pression. La masse rejetée avant
l’arrêt passe de 0,340 kg sans échange à 0,439 puis 0,452 kg. Ces
masses correspondent à des durées différentes. Ce modèle omet le
refroidissement de la paroi et la variation du coefficient avec le
débit. Le [relevé expérimental](methode.md) ne permet pas de choisir
une loi thermique ni d’isoler l’effet du coefficient de décharge.

Sur les 72 simulations, les défauts relatifs de bilan à l’arrêt restent
sous 2,1 × 10⁻¹⁴ pour le réseau et 1,8 × 10⁻¹⁴ pour chaque bras,
en masse et en énergie. Les décisions de lecture restent identiques
sur les deux dernières grilles pour les deux hypothèses.

## Quels écarts se réduisent ?

Sur l’orifice de 7,4 mm, h = 25 réduit l’erreur absolue sur trois
dates du témoin et deux dates avec branches. À la prise 5 du témoin
la réduction est inférieure à 0,01 s, indiscernable sur le graphique.
Pour h = 100, seule la prise 3 du témoin se rapproche de la mesure.
Ces comptages comparent les centres des marques sans arrondir.

Au point 6, le surcroît de délai calculé entre les branches de 5,5 m
et le témoin atteint respectivement 2,28 et 2,27 s pour N = 0,07.
Les deux résultats sont au-dessus de la plage de 1,80 ± 0,40 s.
Les trois autres ouvertures restent dans leurs plages de différence,
bien que les dates elles-mêmes se dégradent. L’écart sur la petite
ouverture est déjà visible sur le tube droit. Une correction thermique
choisie uniquement pour ce cas risquerait de dégrader les autres.

Sur les 24 lectures, une seule reste dans la plage avec h = 25,
la prise 3 du témoin à N = 0,40. Son écart de 0,197 s est à moins
d’un pixel de la borne. Avec h = 100, aucune ne reste dans la plage.
La stabilité du classement ne suffit pas à démontrer la convergence.
Pour Y = 5,5 m en pleine section, le dernier écart de grille au point 6
atteint 0,070 puis 0,079 s. **Le repère de 0,05 s est dépassé** pour
chacune des hypothèses thermiques. La comparaison reste exploratoire.

## Rejeu complémentaire

Depuis ce dossier, le contrôle Python de la [première campagne](README.md#rejeu)
inclut les deux traces thermiques. Pour refaire les 72 calculs supplémentaires
et contrôler chaque valeur avec les mêmes tolérances, utiliser les commandes
suivantes.

```sh
set -eu
d=$(mktemp -d)
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off banc.cpp -o "$d/banc"
for h in 25 100
do
  "$d/banc" "$h" > "$d/paroi-$h.csv"
  python3 -B comparer.py "$d/paroi-$h.csv" "$h"
done
REJEU_PAROI="$d" python3 -B -m unittest -v test_branches.py
```
