# Azote en détente rapide, que change le refroidissement de l’acier ?

Sur l’essai 11 du SINTEF, le calcul avec échange thermique et paroi de capacité
finie retrouve **les 42 passages observés**. Il ne prédit aucun passage dans
les 13 autres fenêtres. L’erreur absolue moyenne des délais passe de
0,994 ms pour le [témoin adiabatique à frottement constant](../paroi_reelle/README.md)
à **0,352 ms**. À PT213, la baisse de 15 bar prévue à tort par ce témoin
disparaît. Le calcul à frottement variable seul dégrade le résultat.

Ce banc extérieur au moteur décrit le premier trajet dans un seul tube.
Le [réseau ramifié de recherche](../../rupture40/README.md) utilise d’autres
hypothèses. Aucune mesure de rupture sur les deux branches ne relie ces
deux expériences. Le [refus du moteur](../../README.md) reste en vigueur.

![Erreur après le premier passage de 2 bar sur chaque voie atteinte](pressions.svg)

## Comparer les temps et les pressions

La [première épreuve](protocole.md) conserve les 55 couples de [position
et baisse de pression](../trajet/README.md). Cinq niveaux, de 2 à 20 bar,
sont suivis sur onze voies. Chaque délai part du franchissement du même
niveau à PT201. Une observation censurée signifie que le niveau n’a pas
été atteint avant la fin de la fenêtre. La moyenne sur 55 borne les délais
par cette fenêtre. Elle inclut donc treize écarts nuls si aucun des deux
signaux ne franchit le seuil. On donne également la moyenne sur 42.

| Calcul sur 2 048 cellules | Passages retrouvés | Prédits seuls | Erreur sur 42 (ms) | Erreur plafonnée sur 55 (ms) |
|---|---:|---:|---:|---:|
| Darcy 0,010 sans échange | 42 | 1 | 0,994 | 0,958 |
| Tube lisse sans échange | 42 | 2 | 1,324 | 1,907 |
| Rugosité supposée, sans échange | 42 | 2 | 1,235 | 1,607 |
| Même rugosité, métal à température imposée | 42 | 0 | 0,351 | 0,268 |
| Même rugosité, 32 couches d’acier | 42 | 0 | 0,352 | 0,269 |

La [deuxième épreuve](controle.md) a été définie après examen du premier
résultat. Elle impose une seule origine temporelle à toutes les voies
et à tous les niveaux. Elle compare la baisse relative à la médiane de
chaque voie entre −45 et −5 ms. Le décalage entre l’horloge du calcul et
celle de l’essai provient uniquement du premier passage de 2 bar à PT201,
environ −78 µs. Les 186 714 échantillons de PT206 à PT216 incluent la
période précédant l’arrivée de l’onde. Il en reste 118 833 après le premier
passage observé de 2 bar sur chaque voie atteinte. PT216 ne franchit pas ce
seuil. Les moyennes pondèrent chaque échantillon de façon identique.

| Hypothèse à 2 048 cellules | Erreur absolue moyenne sur toute la fenêtre (bar) | Après arrivée (bar) | Écarts supérieurs à 1,2 bar sur toute la fenêtre |
|---|---:|---:|---:|
| Darcy 0,010 sans échange | 0,596 | 0,925 | 38 195 |
| Rugosité supposée, sans échange | 0,842 | 1,311 | 65 799 |
| Même rugosité, métal à température imposée | 0,144 | 0,214 | 0 |
| Même rugosité, 32 couches d’acier | 0,141 | 0,211 | 0 |

À PT207 après arrivée, les erreurs passent de 0,446 bar à 0,603 bar
avec température imposée, puis à 0,451 bar avec capacité finie. Le dernier
calcul améliore neuf voies sur dix. L’écart maximal instantané atteint
0,863 bar toutes voies confondues. Le repère de 1,2 bar additionne deux
amplitudes d’incertitude de 0,6 bar. Il n’a pas de niveau de confiance associé.
Les échantillons temporels sont corrélés. Ces essais utilisent tous les
mêmes mesures, y compris pour les variantes décidées en cours de travail.

[Passages et bilans](resultats.json) · [Chroniques par capteur](courbes.json) · [Paroi finie](acier.json)

## Modèle et calcul

La [source primaire](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=4)
donne les propriétés du métal, la géométrie et la rugosité moyenne de la
surface. Le [classeur SINTEF](https://zenodo.org/records/3928227) de
Munkejord et al. (2020, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/))
fournit les positions à 10 °C et les séries brutes. Le banc initialisé à
5,13 MPa absolus et 283,15 K conserve la détente sonique, la géométrie à
10 °C et l’intégrateur du [témoin HEOS](../paroi_reelle/README.md). Le
[programme](thermique.py) construit une copie temporaire de son C++ après
vérification de l’empreinte. Chaque demi-pas local de frottement reçoit
aussi le terme d’énergie de paroi. La table de transport interpole
bilinéairement température, viscosité dynamique, capacité thermique à
pression constante et nombre de Prandtl. Sur les 8 192 centres de maille
thermodynamique, l’écart relatif maximal face à CoolProp est inférieur à
0,0002. Ce contrôle ponctuel ne borne pas toute la table.

Pour le [frottement local](transfert.hpp), avec $Re=|ρv|D/μ$, le produit
$f Re$ vaut 64 jusqu’à 2 300. Au-delà de 4 000, on utilise la
[loi de Haaland](https://engineering.purdue.edu/~wassgren/teaching/ME30900/NotesAndReading/PipeFlows_PipeSystems_LectureNotes.pdf#page=2).
Entre les deux, on pondère continûment les deux produits par une rampe
linéaire. Les deux hypothèses de rugosité de sable équivalente sont
0 et 0,25 µm. La mesure de surface $R_a$ entre 0,2 et 0,3 µm ne fournit
pas cette équivalence. La perte d’énergie cinétique par frottement chauffe
le gaz à énergie totale constante. La convection change son énergie totale.

Pour $Re>10^4$, la variante thermique utilise la température de récupération
et la corrélation de Colburn décrites dans les
[équations 2.55 et 2.63 de l’étude de City University](https://openaccess.city.ac.uk/id/eprint/7934/1/Modelling_of_linebreak_in_high-pressure_gas_pipes.pdf#page=78).
On fixe le facteur de récupération à 0,89. Les propriétés sont évaluées
dans la cellule de gaz, approximation de celles du film. Le terme
convectif turbulent est nul sous le seuil. Ces hypothèses de transfert
quasi permanent à proximité d’une détente sonique restent exploratoires.

```text
T_rec = T + 0,89 v²/(2 cp)
St = 0,023 Re^(−1/5) Pr^(−2/3)
h = St cp |ρv|
source d’énergie volumique = (4/D) h (T_paroi − T_rec)
```

Le [troisième contrôle](paroi.md) remplace la température imposée par la
[conduction radiale](acier.hpp) dans 3,75 mm d’acier. La masse volumique
est de 8 000 kg/m³, la conductivité de 15 W/(m K) et la capacité thermique
de 500 J/(kg K). Les volumes annulaires échangent par les surfaces
cylindriques communes. À l’intérieur, la résistance de la demi-maille
s’ajoute à celle du film. Le flux extérieur est nul. L’intégration explicite
refuse un demi-pas si les conductances cumulées multipliées par sa durée
atteignent la capacité de la couche. L’échange au bord entre dans le gaz
avec le signe opposé à celui de l’acier.

| Cellules gaz | Couches acier | Chaleur reçue par le gaz (kJ) | Refroidissement maximal de la couche interne (K) | Erreur après arrivée (bar) |
|---:|---:|---:|---:|---:|
| 1 024 | 8 | 51,120 | 6,04 | 0,21380 |
| 1 024 | 16 | 51,369 | 6,73 | 0,21167 |
| 2 048 | 16 | 51,372 | 6,79 | 0,21127 |
| 2 048 | 32 | 51,433 | 7,20 | 0,21074 |

Sur les quatre calculs, le défaut de bilan gaz et acier reste inférieur
à 4 × 10⁻⁸ J. Doubler le nombre de couches change encore le refroidissement
maximal de 0,41 K à 2 048 cellules. L’accord sur les pressions ne valide
donc ni le champ thermique ni le débit de fuite. Le transfert à une autre
ouverture, au méthane, à un mélange ou à une onde réfléchie demande une
confrontation indépendante.

## Reproduire

Dans ce répertoire, reprendre Python 3.12, NumPy et CoolProp 8.1.0 ainsi
que g++ du [banc précédent](../paroi_reelle/README.md#rejeu). Définir
`ESSAI11` comme chemin absolu du [classeur vérifié](../../azote/README.md).
Les tests rapides vérifient les identités de bilan et les cas négatifs sur
les preuves enregistrées. Les trois programmes suivants recalculent les
résultats. Les derniers chiffres dépendent de la plateforme.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_thermique.py
out=$(mktemp -d)
python3 -B thermique.py > "$out/resultats.json"
python3 -B courbes.py "$ESSAI11" > "$out/courbes.json"
python3 -B acier.py "$ESSAI11" > "$out/acier.json"
python3 -B figure.py > "$out/pressions.svg"
cmp pressions.svg "$out/pressions.svg"
for fichier in resultats courbes acier
do
  cmp "$fichier.json" "$out/$fichier.json"
done
```
